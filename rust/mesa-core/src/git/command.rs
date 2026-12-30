//! Git as core runs it (git/command.ts `gitCommand` through lib/process.ts's runner): `git -C
//! <cwd> ...` in this process's environment, stdin closed, five seconds at most. A missing git,
//! a timeout or output that is not UTF-8 is `None`, for the original to report.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::shared::process::{Launched, Ran, capture_until, command_failed};

/// `gitCommand`: `Some(Ok(stdout))`, `Some(Err(()))` when git ran and failed.
pub fn git(cwd: &str, args: &[&str]) -> Option<Result<String, ()>> {
    git_within(cwd, args, 5)
}

/// `gitCommand` with its own timeout in seconds.
pub fn git_within(cwd: &str, args: &[&str], seconds: u64) -> Option<Result<String, ()>> {
    let args = [&["-C", cwd], args].concat();
    let ran = crate::shared::process::run("git", &args, seconds)?;
    Some(if ran.ok { Ok(ran.stdout) } else { Err(()) })
}

/// The most bytes `offline` reads.
pub(crate) const MOST: u64 = 8 << 20;

/// Git that reads what is here and asks nothing of the network or the person: a partial clone would
/// otherwise fetch a missing object even on a read. `None` for no answer within `seconds`, or one
/// that is not UTF-8 or is over `MOST`.
pub(crate) fn offline(cwd: &str, args: &[&str], seconds: u64) -> Option<Ran> {
    let mut git = std::process::Command::new("git");
    git.args([
        "-C",
        cwd,
        "--no-replace-objects",
        "-c",
        "core.fsmonitor=false",
    ])
    .args(args)
    .env_remove("GIT_DIR")
    .env_remove("GIT_WORK_TREE")
    .env_remove("GIT_INDEX_FILE")
    .env("GIT_NO_LAZY_FETCH", "1")
    .env("GIT_ALLOW_PROTOCOL", "")
    .env("GIT_TERMINAL_PROMPT", "0");
    let ran = capture_until(&mut git, seconds, None, MOST + 1, &|| false)?;
    let Launched::Done(status, out, err) = ran else {
        return None;
    };
    if out.len() as u64 > MOST {
        return None;
    }
    Some(Ran {
        ok: status.success(),
        code: status.code(),
        stdout: String::from_utf8(out).ok()?,
        stderr: String::from_utf8_lossy(&err).into_owned(),
        failed: command_failed("git", args),
    })
}

/// `gitCommand` with core's errors: the run, failed or not, or a git that does not answer.
pub fn command(
    cwd: &str,
    args: &[&str],
    seconds: u64,
) -> Result<crate::shared::process::Ran, crate::sessions::window::tmux::Failed> {
    crate::shared::process::run("git", &[&["-C", cwd], args].concat(), seconds).ok_or_else(|| {
        crate::sessions::window::tmux::Failed::new(
            "internal",
            format!("git did not answer within {seconds} s"),
        )
    })
}

/// `mustGit`: a git call that must succeed, else `why` and git's reason.
pub fn must(
    cwd: &str,
    args: &[&str],
    why: &str,
    seconds: u64,
) -> Result<String, crate::sessions::window::tmux::Failed> {
    let ran = command(cwd, args, seconds)?;
    if ran.ok {
        return Ok(ran.stdout);
    }
    let detail = ran.detail().unwrap_or_default();
    Err(crate::sessions::window::tmux::Failed::new(
        "usage",
        format!("{why}: {detail}"),
    ))
}

/// What git printed, trimmed; none when it failed or printed nothing.
pub fn said(
    cwd: &str,
    args: &[&str],
) -> Result<Option<String>, crate::sessions::window::tmux::Failed> {
    let ran = command(cwd, args, 5)?;
    Ok(
        Some(crate::shared::formats::schema::js_trim(&ran.stdout).to_owned())
            .filter(|s| ran.ok && !s.is_empty()),
    )
}

/// Origin's default branch as `origin/main`, when this checkout knows it.
pub fn origin_default(cwd: &str) -> Result<Option<String>, crate::sessions::window::tmux::Failed> {
    let args = ["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"];
    said(cwd, &args)
}

/// A default branch's local name: `origin/main` is `main`, a local `release/2` stays.
pub fn local_name(cwd: &str, branch: &str) -> String {
    let remote = format!("refs/remotes/{branch}");
    match git(cwd, &["show-ref", "--verify", "--quiet", &remote]) {
        Some(Ok(_)) => branch.split_once('/').map_or(branch, |(_, b)| b).to_owned(),
        _ => branch.to_owned(),
    }
}

/// Whether `tip` has the commit `commit`.
pub fn has_commit(cwd: &str, tip: &str, commit: &str) -> bool {
    let args = ["merge-base", "--is-ancestor", commit, tip];
    matches!(git(cwd, &args), Some(Ok(_)))
}

/// `resolveCheckout` of `selected` (default: the root) in `project`, with core's errors: the
/// checkout's real path.
pub fn resolve_checkout(
    registry: &[Value],
    project: &str,
    selected: Option<&str>,
) -> Result<String, crate::sessions::window::tmux::Failed> {
    let entry = registry
        .iter()
        .find(|e| e["name"] == project)
        .ok_or_else(|| {
            crate::sessions::window::tmux::Failed::new(
                "not_found",
                format!("no project named {project}; see mesa projects"),
            )
        })?;
    let path = entry["path"].as_str().unwrap_or_default();
    let real = |p: &str| {
        std::fs::canonicalize(p)
            .ok()
            .and_then(|p| p.into_os_string().into_string().ok())
            .ok_or_else(|| {
                crate::sessions::window::tmux::Failed::new(
                    "not_found",
                    format!("checkout {p} is unavailable"),
                )
            })
    };
    let root = real(path)?;
    let top = |at: &str| -> Result<bool, crate::sessions::window::tmux::Failed> {
        let ran = command(at, &["rev-parse", "--show-toplevel"], 5)?;
        Ok(ran.ok
            && real(crate::shared::formats::schema::js_trim(&ran.stdout))
                .ok()
                .as_deref()
                == Some(at))
    };
    if !top(&root)? {
        return Err(crate::sessions::window::tmux::Failed::new(
            "usage",
            format!("{root} is not the top folder of a Git repository"),
        ));
    }
    let at = match selected {
        Some(s) => real(s)?,
        None => root.clone(),
    };
    let listed = crate::worktrees::list::listing(&root)?;
    if !listed
        .iter()
        .filter_map(|w| real(&w.path).ok())
        .any(|p| p == at)
    {
        return Err(crate::sessions::window::tmux::Failed::new(
            "usage",
            format!("{at} is not a worktree of project {project}"),
        ));
    }
    if !top(&at)? {
        return Err(crate::sessions::window::tmux::Failed::new(
            "usage",
            format!("{at} is not the top folder of a Git worktree"),
        ));
    }
    Ok(at)
}

/// `realpathSync.native`, as UTF-8.
fn real(path: &str) -> Option<String> {
    std::fs::canonicalize(path)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
}

/// ctx.open(), the registry, then `resolveCheckout` of `project`'s root: the checkout, or the
/// answer core gives.
pub fn opened_checkout(
    call: &crate::cli::dispatch::Call,
    project: &str,
) -> Result<Value, std::process::ExitCode> {
    checkout_of(call, project, None)
}

/// ctx.open(), the registry, then `resolveCheckout` of `--checkout` (`ctx.absolute`, an empty one
/// is the root) or the project's root: the checkout as core gives it, or its refusal.
pub fn selected_checkout(
    call: &crate::cli::dispatch::Call,
    project: &str,
) -> Result<Value, std::process::ExitCode> {
    let selected = call.values.value("checkout").filter(|s| !s.is_empty());
    let selected = selected
        .map(|s| crate::sessions::record::opened::absolute(s).unwrap_or_else(|| s.to_owned()));
    checkout_of(call, project, selected.as_deref())
}

/// git/service.ts `checkout`: ctx.open(), the registry, `resolveCheckout`.
fn checkout_of(
    call: &crate::cli::dispatch::Call,
    project: &str,
    selected: Option<&str>,
) -> Result<Value, std::process::ExitCode> {
    crate::profile::config::loaded(call)?;
    let registry =
        crate::receipts::record_scope::registry(call).map_err(|f| f.answer(call.json))?;
    let path = resolve_checkout(&registry, project, selected).map_err(|f| f.print(call.json))?;
    Ok(checkout_value(&registry, project, path))
}

/// The checkout as core gives it: whether it is the project's registered root.
fn checkout_value(registry: &[Value], project: &str, path: String) -> Value {
    let entry = registry.iter().find(|e| e["name"] == project);
    let root = entry.and_then(|e| e["path"].as_str()).and_then(real);
    let registered = root.as_deref() == Some(path.as_str());
    json!({"project": project, "path": path, "registered": registered})
}

/// `gitWorktrees`: each worktree's path and branch, from git's NUL-delimited inventory; a
/// failed listing (core's usage error) is `None`.
pub fn worktrees(root: &str) -> Option<Vec<(String, Option<String>)>> {
    let listed = git(root, &["worktree", "list", "--porcelain", "-z"])?.ok()?;
    let mut rows = Vec::new();
    let mut row: Option<(String, Option<String>)> = None;
    for field in listed.split('\0') {
        if field.is_empty() {
            rows.extend(row.take());
        } else if let Some(path) = field.strip_prefix("worktree ") {
            row = Some((path.to_owned(), None));
        } else if let (Some(r), Some(branch)) =
            (row.as_mut(), field.strip_prefix("branch refs/heads/"))
        {
            r.1 = Some(branch.to_owned());
        }
    }
    rows.extend(row);
    Some(rows)
}

/// `listGitBranches`: the local branches with the worktree using each, and the remotes'.
pub fn branches(checkout: Value, root: &str) -> Option<Value> {
    let path = checkout["path"].as_str()?.to_owned();
    let refs = git(
        &path,
        &[
            "for-each-ref",
            "--format=%(refname)%00%(objectname)%00%(upstream:short)",
            "refs/heads/",
            "refs/remotes/",
        ],
    )?
    .ok()?;
    let by_branch = worktrees(root)?;
    let current = git(&path, &["symbolic-ref", "--quiet", "--short", "HEAD"])?.ok();
    let current = current
        .as_deref()
        .map(crate::shared::formats::schema::js_trim);
    let rows: Vec<Vec<&str>> = refs
        .trim_end()
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(|l| l.split('\0').collect())
        .collect();
    let field = |row: &Vec<&str>, i: usize| row.get(i).copied().unwrap_or_default().to_owned();
    let mut branches = Vec::new();
    let mut remotes = Vec::new();
    for row in &rows {
        let reference = field(row, 0);
        if let Some(name) = reference.strip_prefix("refs/heads/") {
            let mut branch = json!({"name": name, "oid": field(row, 1)});
            let upstream = field(row, 2);
            if !upstream.is_empty() {
                branch["upstream"] = json!(upstream);
            }
            // A Map from the worktrees: the last one using a branch wins.
            if let Some((at, _)) = by_branch
                .iter()
                .rev()
                .find(|(_, b)| b.as_deref() == Some(name))
            {
                branch["checkedOutAt"] = json!(at);
            }
            branch["current"] = json!(current == Some(name));
            branches.push(branch);
        } else if let Some(remote) = reference
            .strip_prefix("refs/remotes/")
            .filter(|_| !reference.ends_with("/HEAD"))
        {
            remotes.push(json!(remote));
        }
    }
    Some(json!({"checkout": checkout, "branches": branches, "remotes": remotes}))
}

/// How many commits the checkout `listed` has that its default branch lacks; none without one.
pub fn ahead_of(listed: &Value) -> Option<u64> {
    let range = format!("{}..HEAD", listed["default"].as_str()?);
    let path = listed["checkout"]["path"].as_str()?;
    let count = git(path, &["rev-list", "--count", "--end-of-options", &range])?.ok()?;
    crate::shared::formats::schema::js_trim(&count).parse().ok()
}

/// `listGitStashes`.
pub fn stashes(checkout: Value) -> Option<Value> {
    let listed = git(
        checkout["path"].as_str()?,
        &["stash", "list", "--format=%gd%x00%H%x00%gs"],
    )?
    .ok()?;
    let stashes: Vec<Value> = listed
        .trim_end()
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(|line| {
            let mut parts = line.split('\0');
            let mut next = || parts.next().unwrap_or_default().to_owned();
            json!({"ref": next(), "oid": next(), "message": next()})
        })
        .collect();
    Some(json!({"checkout": checkout, "stashes": stashes}))
}

/// Each line of `patch` with its kind and its place in both texts.
pub fn patch_lines(patch: &str) -> Option<Vec<Value>> {
    let lines = patch.strip_suffix('\n').unwrap_or(patch).split('\n');
    let start = json!({"old": 0, "new": 0, "inHunk": false});
    let read = diff_lines::port::diff_lines(lines.map(str::to_owned).collect(), start).ok()?;
    read["rows"].as_array().cloned()
}

/// `diffRows` in git/diff.ts: a patch's lines (diff-lines' `diffLines`) aligned side by side.
pub fn diff_rows(patch: &str) -> Option<Vec<Value>> {
    if patch.is_empty() {
        return Some(Vec::new());
    }
    let lines = patch_lines(patch)?;
    let mut rows = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let kind = |j: usize| lines.get(j).map(|l| l["kind"].as_str().unwrap_or_default());
        if matches!(kind(i), Some("del" | "add")) {
            let mut removed = Vec::new();
            let mut added = Vec::new();
            while kind(i) == Some("del") {
                removed.push(&lines[i]);
                i += 1;
            }
            while kind(i) == Some("add") {
                added.push(&lines[i]);
                i += 1;
            }
            for j in 0..removed.len().max(added.len()) {
                let (left, right) = (removed.get(j), added.get(j));
                let mut row = json!({
                    "kind": "change",
                    "left": left.map_or(json!(""), |l| l["text"].clone()),
                    "right": right.map_or(json!(""), |r| r["text"].clone()),
                });
                if let Some(l) = left {
                    row["oldLine"] = l["old"].clone();
                }
                if let Some(r) = right {
                    row["newLine"] = r["new"].clone();
                }
                rows.push(row);
            }
            continue;
        }
        let line = &lines[i];
        i += 1;
        rows.push(if kind(i - 1) == Some("context") {
            json!({"kind": "context", "left": line["text"], "right": line["text"], "oldLine": line["old"], "newLine": line["new"]})
        } else {
            json!({"kind": "meta", "left": line["text"], "right": line["text"]})
        });
    }
    Some(rows)
}

/// `diffCounts(diffRows(patch))`: how many lines the patch adds and removes.
pub fn diff_counts(patch: &str) -> Option<Value> {
    let rows = diff_rows(patch)?;
    let count = |side: &str| {
        rows.iter()
            .filter(|r| r["kind"] == "change" && r.get(side).is_some())
            .count()
    };
    Some(json!({"added": count("newLine"), "removed": count("oldLine")}))
}

/// `PATCH_FLAGS` in git/diff.ts: no external or textconv drivers, no colour, renames found.
pub(super) const PATCH_FLAGS: [&str; 4] = [
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--find-renames",
];

/// How a patch is read: only of these literal paths, with every unchanged line, or without the
/// changes that are only white space.
#[derive(Default)]
pub struct Look<'a> {
    pub paths: &'a [String],
    pub full: bool,
    pub ignore_space: bool,
}

impl<'a> Look<'a> {
    /// The look a command's own flags and paths ask for.
    pub fn of(call: &'a crate::cli::dispatch::Call) -> Self {
        Look {
            paths: call.rest("paths"),
            full: call.values.given("full"),
            ignore_space: call.values.given("ignore-whitespace"),
        }
    }

    /// `git diff` with this look, then `refs` and the paths.
    pub fn args<'b>(&'b self, refs: &[&'b str]) -> Vec<&'b str> {
        let mut args = vec!["--literal-pathspecs", "diff"];
        args.extend(PATCH_FLAGS);
        if self.full {
            args.push("--unified=1000000");
        }
        if self.ignore_space {
            args.push("--ignore-all-space");
        }
        args.extend(refs);
        args.push("--");
        args.extend(self.paths.iter().map(String::as_str));
        args
    }
}

/// `readGitDiff`: the working or staged patch of a checkout, or of literal paths in it; with
/// `untracked` its new files too, every line added.
pub fn diff(checkout: Value, look: &Look, staged: bool, untracked: bool) -> Option<Value> {
    let cwd = checkout["path"].as_str()?.to_owned();
    // A file in conflict against our side, as Git's combined patch has two columns of signs.
    let refs: &[&str] = if staged { &["--cached"] } else { &["--ours"] };
    let mut patch = git_within(&cwd, &look.args(refs), 15)?.ok()?;
    let mut out = json!({"checkout": checkout, "staged": staged});
    if let [path] = look.paths {
        out["path"] = json!(path);
    }
    if untracked {
        let (text, omitted) = crate::git::branch_diff::untracked(&cwd, look)?;
        patch.push_str(&text);
        out["omitted"] = json!(omitted);
    }
    out["patch"] = json!(patch);
    out["rows"] = Value::Array(diff_rows(&patch)?);
    Some(out)
}

/// `commitOid` in git/ref.ts: the commit `reference` names, else core's usage message; `None`
/// when git's reason is empty (core then says execFile's own message) or git did not answer.
pub fn commit_oid(cwd: &str, reference: &str) -> Option<Result<String, String>> {
    if reference.is_empty() {
        return Some(Err("commit ref is required".to_owned()));
    }
    let spec = format!("{reference}^{{commit}}");
    let args = [
        "-C",
        cwd,
        "rev-parse",
        "--verify",
        "--end-of-options",
        &spec,
    ];
    let ran = crate::shared::process::run("git", &args, 5)?;
    Some(if ran.ok {
        Ok(crate::shared::formats::schema::js_trim(&ran.stdout).to_owned())
    } else {
        Err(format!("invalid commit ref {reference}: {}", ran.detail()?))
    })
}

/// `commit_oid`, with a git that does not answer as core's internal error.
pub(crate) fn commit(cwd: &str, reference: &str) -> Result<String, crate::cli::output::Failure> {
    use crate::cli::output::Failure;
    commit_oid(cwd, reference)
        .ok_or_else(|| Failure::internal("git did not answer within 5 s"))?
        .map_err(Failure::usage)
}

/// What a commit with no parent is compared with: the hash git gives a tree with nothing in it.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// `compareGitRefs` in git/history.ts: divergence counts and one patch between two commits, or
/// core's usage message for a ref that names none. The base `:root`, which can name no
/// branch, is what is there before a first commit: nothing.
pub fn compare(
    checkout: Value,
    base: &str,
    head: &str,
    look: &Look,
) -> Option<Result<Value, String>> {
    let cwd = checkout["path"].as_str()?.to_owned();
    // Promise.all: an empty ref rejects before git answers; else the first git to fail, so two
    // refusals that differ are a race, left to the original.
    if base.is_empty() || head.is_empty() {
        return Some(Err("commit ref is required".to_owned()));
    }
    let from = match base {
        ":root" => Ok(EMPTY_TREE.to_owned()),
        base => commit_oid(&cwd, base)?,
    };
    let (base, head) = match (from, commit_oid(&cwd, head)?) {
        (Ok(b), Ok(h)) => (b, h),
        (Err(b), Err(h)) if b != h => return None,
        (Err(e), _) | (_, Err(e)) => return Some(Err(e)),
    };
    let range = match base.as_str() {
        EMPTY_TREE => head.clone(),
        base => format!("{base}...{head}"),
    };
    let counts = git(&cwd, &["rev-list", "--left-right", "--count", &range])?.ok()?;
    let patch = git_within(&cwd, &look.args(&[&base, &head]), 30)?.ok()?;
    let mut counts = crate::shared::formats::schema::js_trim(&counts).split_whitespace();
    let mut count = || counts.next().unwrap_or("0").parse::<u64>().ok();
    let (behind, ahead) = (count()?, count()?);
    let rows = diff_rows(&patch)?;
    Some(Ok(json!({
        "checkout": checkout,
        "base": base,
        "head": head,
        "behind": behind,
        "ahead": ahead,
        "patch": patch,
        "rows": rows,
    })))
}

/// `name` when git takes it as a branch name, else core's usage error; a git that does not answer is
/// core's internal error.
pub(crate) fn checked_branch(
    cwd: &str,
    name: &str,
) -> Result<Result<String, String>, crate::sessions::window::tmux::Failed> {
    if name.is_empty() || name.contains('\0') {
        return Ok(Err("branch name is required".to_owned()));
    }
    let checked = command(cwd, &["check-ref-format", "--branch", name], 5)?;
    Ok(match checked {
        ran if ran.ok && crate::shared::formats::schema::js_trim(&ran.stdout) == name => {
            Ok(name.to_owned())
        }
        _ => Err(format!("{name} is not a valid branch name")),
    })
}

/// `gitTracking`: the checkout's branch and its configured remote upstream, or core's usage error;
/// `None` for a git that does not answer.
pub fn tracking(checkout: Value) -> Option<Result<Value, String>> {
    match tracked(checkout) {
        Ok(target) => Some(Ok(target)),
        Err(f) if f.code == "usage" => Some(Err(f.message)),
        Err(_) => None,
    }
}

/// `gitTracking` with core's errors: usage for a branch with no upstream, internal for a git that
/// does not answer.
pub fn tracked(checkout: Value) -> Result<Value, crate::sessions::window::tmux::Failed> {
    let usage = |m: String| crate::sessions::window::tmux::Failed::new("usage", m);
    let cwd = checkout["path"].as_str().unwrap_or_default().to_owned();
    let run = |args: &[&str]| -> Result<Option<String>, crate::sessions::window::tmux::Failed> {
        let ran = command(&cwd, args, 5)?;
        Ok(ran.ok.then_some(ran.stdout))
    };
    let Some(current) = run(&["symbolic-ref", "--quiet", "--short", "HEAD"])? else {
        return Err(usage(
            "select a branch before pushing or pulling".to_owned(),
        ));
    };
    let branch =
        checked_branch(&cwd, crate::shared::formats::schema::js_trim(&current))?.map_err(usage)?;
    let config = |key: String| -> Result<String, crate::sessions::window::tmux::Failed> {
        Ok(run(&["config", "--get", &key])?
            .map(|o| crate::shared::formats::schema::js_trim(&o).to_owned())
            .unwrap_or_default())
    };
    let remote = config(format!("branch.{branch}.remote"))?;
    let merge = config(format!("branch.{branch}.merge"))?;
    let remotes = run(&["remote"])?;
    let known = remotes
        .as_ref()
        .is_some_and(|r| r.split('\n').any(|l| l == remote));
    let Some(upstream) = merge
        .strip_prefix("refs/heads/")
        .filter(|_| !remote.is_empty() && remote != "." && known)
    else {
        return Err(usage(format!(
            "branch {branch} has no supported remote upstream; set its upstream in Git first"
        )));
    };
    let upstream = checked_branch(&cwd, upstream)?.map_err(usage)?;
    Ok(json!({"checkout": checkout, "branch": branch, "remote": remote, "upstream": upstream}))
}

const UNMERGED: [&str; 7] = ["DD", "AU", "UD", "UA", "DU", "AA", "UU"];

/// `changesOf`: `git status --porcelain=v1 -z` as changes.
pub(crate) fn changes(output: &str) -> Vec<Value> {
    let fields: Vec<&str> = output.split('\0').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < fields.len() {
        let field = fields[i];
        i += 1;
        if field.is_empty() {
            continue;
        }
        let mut chars = field.chars();
        let index = chars.next().unwrap_or(' ').to_string();
        let tree = chars.next().unwrap_or(' ').to_string();
        let path: String = field.chars().skip(3).collect();
        let mut change = json!({"path": path, "index": index, "workingTree": tree});
        if ["R", "C"].contains(&index.as_str()) || ["R", "C"].contains(&tree.as_str()) {
            change["oldPath"] = fields.get(i).map_or(Value::Null, |p| json!(p));
            i += 1;
            if change["oldPath"].is_null() {
                change.as_object_mut().map(|c| c.remove("oldPath"));
            }
        }
        if UNMERGED.contains(&format!("{index}{tree}").as_str()) {
            change["conflicted"] = json!(true);
        }
        out.push(change);
    }
    out
}

/// `readGitStatus` of a checkout.
pub fn status(checkout: Value) -> Option<Value> {
    let path = checkout["path"].as_str()?.to_owned();
    let branch = match git(&path, &["symbolic-ref", "--quiet", "--short", "HEAD"])? {
        Ok(out) => json!(crate::shared::formats::schema::js_trim(&out)),
        Err(()) => Value::Null,
    };
    let output = git(
        &path,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?
    .ok()?;
    let hook = match git(&path, &["rev-parse", "--git-path", "hooks/pre-commit"])? {
        Ok(out) => Some(Path::new(&path).join(crate::shared::formats::schema::js_trim(&out))),
        Err(()) => None,
    };
    let runs = |hook: PathBuf| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(hook).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    let operation = match git(&path, &["rev-parse", "--absolute-git-dir"])? {
        Err(()) => Value::Null,
        Ok(dir) => operation(&PathBuf::from(crate::shared::formats::schema::js_trim(
            &dir,
        ))),
    };
    Some(json!({
        "checkout": checkout,
        "branch": branch,
        "changes": changes(&output),
        "operation": operation,
        "hooks": {"preCommit": hook.is_some_and(runs)},
    }))
}

/// `operationIn` of the checkout at `cwd`: the rebase, merge, cherry-pick or revert stopped in it.
pub fn operation_in(cwd: &str) -> Result<Option<String>, crate::sessions::window::tmux::Failed> {
    let ran = command(cwd, &["rev-parse", "--absolute-git-dir"], 5)?;
    if !ran.ok {
        return Ok(None);
    }
    let dir = PathBuf::from(crate::shared::formats::schema::js_trim(&ran.stdout));
    Ok(operation(&dir).as_str().map(str::to_owned))
}

/// `operationIn`: the rebase, merge, cherry-pick or revert stopped in a git dir.
fn operation(dir: &Path) -> Value {
    if dir.join("rebase-apply/applying").exists() {
        return Value::Null;
    }
    let marks: [(&str, &[&str]); 4] = [
        ("rebase", &["rebase-merge", "rebase-apply"]),
        ("merge", &["MERGE_HEAD"]),
        ("cherry-pick", &["CHERRY_PICK_HEAD"]),
        ("revert", &["REVERT_HEAD"]),
    ];
    marks
        .iter()
        .find(|(_, files)| files.iter().any(|f| dir.join(f).exists()))
        .map_or(Value::Null, |(op, _)| json!(op))
}

/// `currentBranch`: the branch checked out at `cwd`, none when detached.
pub fn current_branch(cwd: &str) -> Result<Option<String>, crate::sessions::window::tmux::Failed> {
    let ran = command(cwd, &["symbolic-ref", "--quiet", "--short", "HEAD"], 5)?;
    Ok(ran
        .ok
        .then(|| crate::shared::formats::schema::js_trim(&ran.stdout).to_owned())
        .filter(|b| !b.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_rows_pair_removed_and_added_lines() {
        let patch = "diff --git a/x b/x\n@@ -1,3 +1,3 @@\n a\n-b\n-c\n+B\n d\n";
        assert_eq!(
            diff_rows(patch).map(Value::Array),
            Some(json!([
                {"kind": "meta", "left": "diff --git a/x b/x", "right": "diff --git a/x b/x"},
                {"kind": "meta", "left": "@@ -1,3 +1,3 @@", "right": "@@ -1,3 +1,3 @@"},
                {"kind": "context", "left": "a", "right": "a", "oldLine": 1, "newLine": 1},
                {"kind": "change", "left": "b", "right": "B", "oldLine": 2, "newLine": 2},
                {"kind": "change", "left": "c", "right": "", "oldLine": 3},
                {"kind": "context", "left": "d", "right": "d", "oldLine": 4, "newLine": 3},
            ]))
        );
    }

    #[test]
    fn porcelain_changes_keep_renames_and_conflicts() {
        let out = "?? new file.txt\0R  b.txt\0a.txt\0UU both.txt\0 M x\0";
        assert_eq!(
            Value::Array(changes(out)),
            json!([
                {"path": "new file.txt", "index": "?", "workingTree": "?"},
                {"path": "b.txt", "index": "R", "workingTree": " ", "oldPath": "a.txt"},
                {"path": "both.txt", "index": "U", "workingTree": "U", "conflicted": true},
                {"path": "x", "index": " ", "workingTree": "M"},
            ])
        );
    }
}
