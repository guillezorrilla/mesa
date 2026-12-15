//! `mesa worktrees stale`: a project's finished linked worktrees, each with why it is finished,
//! when it was last active and its size on disk. Finished is: no unended session, not pinned,
//! nothing staged, modified or untracked, idle long enough, and its branch merged into the default
//! branch or by its pull request. One whose facts cannot be read is never finished, only counted.

use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::ExitCode;
use std::sync::OnceLock;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::shared::schema::js_trim;
use crate::worktrees::list::{Inventory, format_bytes, inventory};
use crate::worktrees::marks::resting_at;

/// `--idle` when it is not given.
const IDLE_DAYS: u64 = 7;
const DAY_MS: i64 = 86_400_000;
/// Worktrees looked at side by side, as sizes are measured.
const AT_ONCE: usize = 4;

/// Which worktrees a scan may list.
pub(crate) struct Rule<'a> {
    pub idle_days: u64,
    /// These checkouts only, every linked one when empty.
    pub only: &'a [&'a str],
    /// No one looks at the list first (worktrees/sweep.rs): one opened in the last day stays too.
    pub unattended: bool,
}

/// A project's scan.
pub(crate) struct Scan {
    /// The default branch's name, when the project has one.
    pub base: Option<String>,
    /// The finished worktrees: `path`, `branch`, `reason`, `sizeBytes`, `lastActivity`.
    pub rows: Vec<Value>,
    /// The others, and why each is not finished.
    pub left_out: Vec<(String, String)>,
    /// How many of those could not be read.
    pub unknown: usize,
    /// The commit each of `rows` was found merged at, by path.
    pub heads: std::collections::HashMap<String, Value>,
}

impl Scan {
    pub(crate) fn total_bytes(&self) -> Value {
        total(&self.rows)
    }
}

/// The sizes in `rows` together; one not measured adds nothing.
pub(crate) fn total(rows: &[Value]) -> Value {
    let sum = rows.iter().filter_map(|r| r["sizeBytes"].as_f64()).sum();
    crate::shared::js_json::number(sum)
}

/// What a look at one worktree found.
enum Found {
    Finished { reason: &'static str, last_ms: i64 },
    Not(String),
    Unknown(String),
}

/// `--idle`, or the CLI's usage error.
pub(crate) fn idle_days(call: &Call) -> Result<u64, ExitCode> {
    match crate::sessions::record::lookups::whole_flag(call, "idle") {
        Some(code) => Err(code),
        None => Ok(call
            .values
            .value("idle")
            .and_then(|v| js_trim(v).parse().ok())
            .unwrap_or(IDLE_DAYS)),
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(stale(call).unwrap_or_else(|code| code))
}

fn stale(call: &Call) -> Result<ExitCode, ExitCode> {
    let project = call.arg("project");
    let idle_days = idle_days(call)?;
    let progress = crate::worktrees::progress::Progress::start(call, project, "scan");
    let scan = scan(
        call,
        project,
        &Rule {
            idle_days,
            only: &[],
            unattended: false,
        },
        |done, total, rows| progress.step(json!({"done": done, "total": total, "rows": rows})),
    )?;
    let mut data = json!({
        "project": project,
        "idleDays": idle_days,
        "rows": scan.rows,
        "totalBytes": scan.total_bytes(),
        "unknown": scan.unknown,
    });
    if let Some(base) = &scan.base {
        data["base"] = json!(base);
    }
    Ok(say_data(call.json, &data, &text(&scan)))
}

/// A scan as text: a line per worktree, then what they free and how many were not read.
pub(crate) fn text(scan: &Scan) -> String {
    let mut lines: Vec<String> = scan
        .rows
        .iter()
        .map(|r| {
            let s = |key: &str| r[key].as_str().unwrap_or_default();
            format!(
                "{}  {}  {}  last active {}  {}",
                s("branch"),
                s("reason"),
                r["sizeBytes"]
                    .as_f64()
                    .map_or("size unknown".to_owned(), format_bytes),
                s("lastActivity"),
                s("path"),
            )
        })
        .collect();
    lines.push(match scan.rows.len() {
        0 => "nothing to clean up".to_owned(),
        n => format!(
            "{n} finished, frees {}",
            format_bytes(scan.total_bytes().as_f64().unwrap_or(0.0))
        ),
    });
    if scan.unknown > 0 {
        lines.push(format!("{} could not be read, left out", scan.unknown));
    }
    lines.join("\n")
}

/// The finished worktrees of `project` under `rule`; `step` hears how many of the linked ones it
/// has looked at, of how many, and the rows so far.
pub(crate) fn scan(
    call: &Call,
    project: &str,
    rule: &Rule,
    step: impl Fn(usize, usize, &[Value]),
) -> Result<Scan, ExitCode> {
    let json = call.json;
    let Inventory { root, rows, .. } = inventory(call, project)?;
    let base = crate::worktrees::list::default_ref(call, project, &root)
        .map_err(|failed| failed.print(json))?;
    let marks = crate::worktrees::marks::read(call).map_err(|f| f.answer(json))?;
    let registry = crate::receipts::record_scope::registry(call).map_err(|f| f.answer(json))?;
    let now = crate::shared::state::now_ms();
    let linked: Vec<&Value> = rows
        .iter()
        .filter(|r| r["main"] != true)
        .filter(|r| rule.only.is_empty() || rule.only.iter().any(|p| r["path"] == *p))
        .collect();
    let look = Look {
        kept: kept_branches(&root, base.as_deref()),
        root: &root,
        base: base.as_deref(),
        marks: &marks,
        projects: registry.iter().filter_map(|e| e["path"].as_str()).collect(),
        unattended: rule.unattended,
        now,
        before_ms: i64::try_from(rule.idle_days)
            .unwrap_or(i64::MAX)
            .saturating_mul(DAY_MS)
            .saturating_neg()
            .saturating_add(now),
        pull_requests: OnceLock::new(),
    };
    let sizes = crate::profile::context::path_of(call, "worktreeSizes");
    let mut found = Scan {
        base: base.as_deref().map(|b| local(&root, b)),
        rows: Vec::new(),
        left_out: Vec::new(),
        unknown: 0,
        heads: std::collections::HashMap::new(),
    };
    step(0, linked.len(), &[]);
    for (i, some) in linked.chunks(AT_ONCE).enumerate() {
        let looks: Vec<Found> = std::thread::scope(|s| {
            let runs: Vec<_> = some.iter().map(|row| s.spawn(|| look.at(row))).collect();
            runs.into_iter()
                .map(|r| {
                    r.join()
                        .unwrap_or_else(|_| Found::Unknown("it could not be read".into()))
                })
                .collect()
        });
        let mut finished = Vec::new();
        for (row, look) in some.iter().zip(looks) {
            let path = row["path"].as_str().unwrap_or_default().to_owned();
            match look {
                Found::Finished { reason, last_ms } => finished.push((path, row, reason, last_ms)),
                Found::Not(why) => found.left_out.push((path, why)),
                Found::Unknown(why) => {
                    found.unknown += 1;
                    found.left_out.push((path, why));
                }
            }
        }
        let paths: Vec<String> = finished.iter().map(|(path, ..)| path.clone()).collect();
        let measured = crate::worktrees::list::measure_sizes(Path::new(&sizes), &paths, false)
            .map_err(|f| f.answer(json))?;
        for ((path, row, reason, last_ms), (bytes, _)) in finished.into_iter().zip(measured) {
            found.heads.insert(path.clone(), row["head"].clone());
            found.rows.push(json!({
                "path": path,
                "branch": row["branch"],
                "reason": reason,
                "sizeBytes": bytes.map_or(Value::Null, crate::shared::js_json::number),
                "lastActivity": crate::shared::state::iso(last_ms),
            }));
        }
        let done = (i * AT_ONCE + some.len()).min(linked.len());
        step(done, linked.len(), &found.rows);
    }
    Ok(found)
}

/// A default branch's local name: `origin/main` is `main`, a local `release/2` stays.
fn local(root: &str, base: &str) -> String {
    let remote = format!("refs/remotes/{base}");
    match crate::git::command::git(root, &["show-ref", "--verify", "--quiet", &remote]) {
        Some(Ok(_)) => base.split_once('/').map_or(base, |(_, b)| b).to_owned(),
        _ => base.to_owned(),
    }
}

/// The branches no cleanup deletes: the configured base and origin's default.
fn kept_branches(root: &str, base: Option<&str>) -> Vec<String> {
    let origin = crate::git::command::git(
        root,
        &["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"],
    )
    .and_then(Result::ok);
    base.into_iter()
        .chain(origin.as_deref().map(js_trim))
        .map(|b| local(root, b))
        .collect()
}

/// What every look at one of a project's worktrees needs.
struct Look<'a> {
    root: &'a str,
    base: Option<&'a str>,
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

impl Look<'_> {
    /// Cheapest first, so one that a fact here rules out costs no read that could fail.
    fn at(&self, row: &Value) -> Found {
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
        if let Some(mark) = self.marks.get(path) {
            if mark["pinned"] == true {
                return Found::Not("it is pinned".into());
            }
            if let Some(why) = resting_at(mark, self.now).filter(|_| self.unattended) {
                return Found::Not(why);
            }
        }
        if let Some(holder) = row["holders"].as_array().and_then(|h| h.first()) {
            let id = holder["id"].as_str().unwrap_or_default();
            return Found::Not(format!("session {id} runs in it"));
        }
        let status = ["status", "--porcelain=v1", "-z", "--untracked-files=all"];
        let Some(Ok(status)) = crate::git::command::git_within(path, &status, 30) else {
            return Found::Unknown("its changes could not be read".into());
        };
        if let Some(changed) = changed(&status) {
            return Found::Not(changed);
        }
        match crate::git::command::operation_in(path) {
            Ok(None) => {}
            Ok(Some(operation)) => return Found::Not(format!("a {operation} is in progress")),
            Err(_) => return Found::Unknown("its state could not be read".into()),
        }
        let Some(last_ms) = last_activity(path) else {
            return Found::Unknown("its last activity could not be read".into());
        };
        if last_ms > self.before_ms {
            let at = crate::shared::state::iso(last_ms);
            return Found::Not(format!("it was active at {at}"));
        }
        if self.base.is_some_and(|base| holds(self.root, base, head)) {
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
            .get_or_init(|| match crate::git::command::git(self.root, &["remote"]) {
                // With no remote there is no pull request to read.
                Some(Ok(remotes)) if js_trim(&remotes).is_empty() => Ok((Vec::new(), false)),
                _ => crate::git::pull_requests::list(self.root).unwrap_or(Err("timeout")),
            })
            .as_ref()
            .map_err(|why| *why)?;
        let took = |prs: &[Value]| {
            crate::git::pull_requests::match_branches(prs, &[(branch.to_owned(), Vec::new())])
                .iter()
                .any(|(pr, _)| {
                    pr["state"] == "MERGED"
                        && pr["headRefOid"]
                            .as_str()
                            .is_some_and(|tip| tip == head || holds(self.root, tip, head))
                })
        };
        if took(listed) {
            return Ok(true);
        }
        // gh's list stops at its limit: an older pull request is asked for by its branch.
        Ok(*cut && took(&crate::git::pull_requests::of_branch(self.root, branch)?))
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
    (n > 0).then(|| {
        let files = if n == 1 { "file" } else { "files" };
        format!("{n} {files} changed since the scan")
    })
}

/// Whether `tip` has the commit `head`.
fn holds(root: &str, tip: &str, head: &str) -> bool {
    let args = ["merge-base", "--is-ancestor", head, tip];
    matches!(crate::git::command::git(root, &args), Some(Ok(_)))
}

/// When a clean worktree last changed: its last commit, or the newest of its tracked files and of
/// its top ignored entries (an edited .env; not each file in node_modules).
pub(crate) fn last_activity(path: &str) -> Option<i64> {
    let git = |args: &[&str]| crate::git::command::git_within(path, args, 30)?.ok();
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
