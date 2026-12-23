//! Whether a linked worktree is finished, which is when a cleanup may remove it: no unended session,
//! not pinned, nothing staged, modified or untracked, idle long enough, and its branch merged into
//! the default branch or by its pull request. One whose facts cannot be read is never finished.

use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::OnceLock;

use serde_json::{Map, Value};

use crate::git::command::{self, has_commit, local_name, origin_default};
use crate::git::pull_requests::{self, is_from};
use crate::impact::report::counted;
use crate::shared::formats::schema::js_trim;
use crate::shared::state::{iso, now_ms};
use crate::worktrees::marks::{DAY_MS, is_pinned, resting_at};

/// What a look at one worktree found.
pub(crate) enum Found {
    Finished { reason: &'static str, last_ms: i64 },
    Not(String),
    Unknown(String),
}

/// What every look at one of a project's worktrees needs.
pub(crate) struct Look<'a> {
    root: &'a str,
    base: Option<&'a str>,
    /// The branches no cleanup deletes: the configured base and origin's default.
    kept: Vec<String>,
    marks: &'a Map<String, Value>,
    /// Every registered project's folder.
    projects: Vec<&'a str>,
    unattended: bool,
    now: i64,
    /// The latest activity that still counts as idle.
    before_ms: i64,
    /// The project's pull requests and whether gh's list was cut, asked for once, when needed.
    pull_requests: OnceLock<Result<(Vec<Value>, bool), &'static str>>,
}

impl<'a> Look<'a> {
    /// At the worktrees of the project at `root`, idle for `idle_days`; `unattended` as in
    /// worktrees/cleanup/scan.rs's Rule.
    pub(crate) fn new(
        root: &'a str,
        base: Option<&'a str>,
        marks: &'a Map<String, Value>,
        registry: &'a [Value],
        idle_days: u64,
        unattended: bool,
    ) -> Look<'a> {
        let origin = origin_default(root).ok().flatten();
        let now = now_ms();
        let idle_ms = i64::try_from(idle_days)
            .unwrap_or(i64::MAX)
            .saturating_mul(DAY_MS);
        Look {
            root,
            base,
            kept: base
                .into_iter()
                .chain(origin.as_deref())
                .map(|branch| local_name(root, branch))
                .collect(),
            marks,
            projects: registry.iter().filter_map(|e| e["path"].as_str()).collect(),
            unattended,
            now,
            before_ms: now.saturating_sub(idle_ms),
            pull_requests: OnceLock::new(),
        }
    }

    /// Cheapest first, so one that a fact here rules out costs no read that could fail.
    pub(crate) fn at(&self, row: &Value) -> Found {
        let path = row["path"].as_str().unwrap_or_default();
        let state = row["state"].as_str().unwrap_or_default();
        let (Some(branch), Some(head)) = (row["branch"].as_str(), row["head"].as_str()) else {
            return Found::Not(format!("it is {state}, on no branch"));
        };
        if state != "ready" {
            return Found::Not(format!("it is {state}"));
        }
        if self.kept.iter().any(|b| b == branch) {
            return Found::Not(format!("{branch} is the default branch"));
        }
        if self.projects.contains(&path) {
            return Found::Not("it is a registered project's folder".into());
        }
        if is_pinned(self.marks, path) {
            return Found::Not("it is pinned".into());
        }
        if self.unattended
            && let Some(why) = self.marks.get(path).and_then(|m| resting_at(m, self.now))
        {
            return Found::Not(why);
        }
        if let Some(holder) = row["holders"].as_array().and_then(|h| h.first()) {
            let id = holder["id"].as_str().unwrap_or_default();
            return Found::Not(format!("session {id} runs in it"));
        }
        let status = ["status", "--porcelain=v1", "-z", "--untracked-files=all"];
        let Some(Ok(status)) = command::git_within(path, &status, 30) else {
            return Found::Unknown("its changes could not be read".into());
        };
        if let Some(changed) = changed(&status) {
            return Found::Not(changed);
        }
        match command::operation_in(path) {
            Ok(None) => {}
            Ok(Some(operation)) => return Found::Not(format!("a {operation} is in progress")),
            Err(_) => return Found::Unknown("its state could not be read".into()),
        }
        let Some(last_ms) = last_activity(path) else {
            return Found::Unknown("its last activity could not be read".into());
        };
        if last_ms > self.before_ms {
            let at = iso(last_ms);
            return Found::Not(format!("it was active at {at}"));
        }
        if self
            .base
            .is_some_and(|base| has_commit(self.root, base, head))
        {
            return Found::Finished {
                reason: "merged",
                last_ms,
            };
        }
        match self.merged_by_pull_request(branch, head) {
            Ok(true) => Found::Finished {
                reason: "pr-merged",
                last_ms,
            },
            Ok(false) => Found::Not("its branch is not merged".into()),
            Err(_) => Found::Unknown("its pull request could not be read".into()),
        }
    }

    /// Whether a merged pull request of `branch` took every commit up to `head`: one merged before
    /// later commits does not count, and neither does a fork's branch of the same name.
    fn merged_by_pull_request(&self, branch: &str, head: &str) -> Result<bool, &'static str> {
        let (listed, cut) = self
            .pull_requests
            .get_or_init(|| match command::git(self.root, &["remote"]) {
                // With no remote there is no pull request to read.
                Some(Ok(remotes)) if js_trim(&remotes).is_empty() => Ok((Vec::new(), false)),
                _ => pull_requests::list(self.root),
            })
            .as_ref()
            .map_err(|why| *why)?;
        let took = |prs: &[Value]| {
            prs.iter().filter(|pr| is_from(pr, branch)).any(|pr| {
                pr["state"] == "MERGED"
                    && pr["headRefOid"]
                        .as_str()
                        .is_some_and(|tip| tip == head || has_commit(self.root, tip, head))
            })
        };
        if took(listed) {
            return Ok(true);
        }
        // gh's list stops at its limit: an older pull request is asked for by its branch.
        Ok(*cut && took(&pull_requests::of_branch(self.root, branch)?))
    }
}

/// `1 file changed since the scan`, of `git status --porcelain -z`; none when it is clean.
pub(crate) fn changed(status: &str) -> Option<String> {
    let mut fields = status.split('\0').filter(|s| !s.is_empty());
    let mut n = 0;
    while let Some(field) = fields.next() {
        n += 1;
        // A rename's old name is a field of its own.
        if field.starts_with(['R', 'C']) {
            fields.next();
        }
    }
    (n > 0).then(|| format!("{} changed since the scan", counted(n, "file")))
}

/// When a clean worktree last changed: its last commit, or the newest of its tracked files and of
/// its top ignored entries (an edited .env; not each file in node_modules).
pub(crate) fn last_activity(path: &str) -> Option<i64> {
    let git = |args: &[&str]| command::git_within(path, args, 30)?.ok();
    let commit: i64 = js_trim(&git(&["log", "-1", "--format=%ct"])?)
        .parse()
        .ok()?;
    let tracked = git(&["ls-files", "-z"])?;
    let ignored = git(&[
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
        "-z",
    ])?;
    let mut last = commit * 1000;
    for name in tracked.split('\0').chain(ignored.split('\0')) {
        if name.is_empty() {
            continue;
        }
        match std::fs::symlink_metadata(Path::new(path).join(name)) {
            Ok(meta) => last = last.max(meta.mtime() * 1000 + meta.mtime_nsec() / 1_000_000),
            // A sparse checkout's files are tracked and not there.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(last)
}
