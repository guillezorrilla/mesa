//! `worktrees list` (listWorktrees, withDetails): Git's inventory of a project's checkouts, each
//! with its state, uncommitted changes, commits ahead of the default branch, when it was made, and
//! the operation it is stopped in, and the unfinished sessions holding it (checkoutHolders).

use std::path::Path;
use std::process::ExitCode;
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::git::git;
use crate::output::{say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // The CLI's filters: an empty one filters nothing.
    let flag = |name: &str| call.values.value(name).filter(|v| !v.is_empty());
    let state = flag("state");
    if state.is_some_and(|s| !["ready", "locked", "stale", "detached", "recycled"].contains(&s)) {
        let message = "state must be ready, locked, stale, detached, or recycled";
        return Some(usage_error(json, message));
    }
    if call.values.given("refresh") && !call.values.given("sizes") {
        return Some(usage_error(json, "--refresh needs --sizes"));
    }
    if call.values.given("sizes") {
        return None;
    }
    let project = call.one("project")?;
    let checkout = match crate::git::opened_checkout(call, project)? {
        Ok(checkout) => checkout,
        Err(code) => return Some(code),
    };
    let root = checkout["path"].as_str()?.to_owned();
    let sessions = crate::profile::path_of(call, "sessions");
    let records: Vec<Value> = match crate::session_goals::list(Path::new(&sessions))? {
        Ok(records) => records.into_iter().map(Value::Object).collect(),
        Err(failed) => return Some(failed.answer(json)),
    };
    let recycle = format!("{}/recycle/", crate::profile::path_of(call, "root"));
    let mut rows = Vec::new();
    for listed in list(&root)? {
        let path = listed.path.as_str();
        let available = Path::new(path).exists();
        let path = if available {
            std::fs::canonicalize(path).ok()?.to_str()?.to_owned()
        } else {
            path.to_owned()
        };
        let state = if !available || listed.prunable {
            "stale"
        } else if listed.locked.is_some() {
            "locked"
        } else if path.starts_with(&recycle) {
            "recycled"
        } else if listed.detached {
            "detached"
        } else {
            "ready"
        };
        let mut row = json!({"path": path});
        if let Some(branch) = listed.branch.filter(|b| !b.is_empty()) {
            row["branch"] = json!(branch);
        }
        if let Some(head) = listed.head.filter(|h| !h.is_empty()) {
            row["head"] = json!(head);
        }
        row["main"] = json!(path == root);
        row["state"] = json!(state);
        let holders: Vec<Value> = crate::holders::checkout_holders(&records, project, &root, &path)
            .into_iter()
            .map(|r| {
                let mut holder = json!({"id": r["id"]});
                if crate::js_json::truthy(&r["name"]) {
                    holder["name"] = r["name"].clone();
                }
                holder["state"] = r["lastState"]["state"].clone();
                holder["at"] = r["lastState"]["at"].clone();
                holder
            })
            .collect();
        row["holders"] = Value::Array(holders);
        rows.push(row);
    }
    let (branch, holder) = (flag("branch"), flag("holder"));
    rows.retain(|r| {
        branch.is_none_or(|b| r["branch"].as_str().is_some_and(|x| x.contains(b)))
            && holder.is_none_or(|h| {
                r["holders"]
                    .as_array()
                    .is_some_and(|hs| hs.iter().any(|x| x["id"] == h))
            })
            && state.is_none_or(|s| r["state"] == s)
    });
    let base = match rows.iter().find(|r| r["main"] == true) {
        None => None,
        Some(_) => default_branch(call, project, &root)?,
    };
    for row in &mut rows {
        if row["state"] == "stale" || row["state"] == "locked" {
            continue;
        }
        details(row, base.as_deref())?;
    }
    let text = rows
        .iter()
        .map(|r| {
            let label = if r["main"] == true {
                "main"
            } else {
                r["branch"].as_str().unwrap_or("detached")
            };
            let holders: Vec<&str> = r["holders"]
                .as_array()
                .map(|hs| hs.iter().filter_map(|h| h["id"].as_str()).collect())
                .unwrap_or_default();
            format!(
                "{label}  {}  {}  {}",
                r["path"].as_str().unwrap_or_default(),
                r["state"].as_str().unwrap_or_default(),
                holders.join(",")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let text = if text.is_empty() {
        "no worktrees".to_string()
    } else {
        text
    };
    Some(say_data(json, &Value::Array(rows), &text))
}

pub(crate) struct Listed {
    pub path: String,
    pub head: Option<String>,
    pub branch: Option<String>,
    detached: bool,
    /// Why git locked it, empty for no reason given.
    pub locked: Option<String>,
    prunable: bool,
}

/// `gitWorktrees`: git's NUL-delimited inventory; a failed listing (core's usage error) is `None`.
fn list(root: &str) -> Option<Vec<Listed>> {
    listing(root).ok()
}

/// `gitWorktrees` with core's errors: a failed listing's usage error, a git that does not answer.
pub(crate) fn listing(root: &str) -> Result<Vec<Listed>, crate::tmux::Failed> {
    use crate::tmux::Failed;
    let ran = crate::process::run(
        "git",
        &["-C", root, "worktree", "list", "--porcelain", "-z"],
        5,
    )
    .ok_or_else(|| Failed::new("internal", "git did not answer within 5 s"))?;
    if !ran.ok {
        let detail = ran.detail().unwrap_or_default();
        return Err(Failed::new(
            "usage",
            format!("cannot list worktrees: {detail}"),
        ));
    }
    let listed = ran.stdout;
    let mut rows = Vec::new();
    let mut row: Option<Listed> = None;
    for field in listed.split('\0') {
        if field.is_empty() {
            rows.extend(row.take());
        } else if let Some(path) = field.strip_prefix("worktree ") {
            row = Some(Listed {
                path: path.to_owned(),
                head: None,
                branch: None,
                detached: false,
                locked: None,
                prunable: false,
            });
        } else if let Some(r) = row.as_mut() {
            if let Some(head) = field.strip_prefix("HEAD ") {
                r.head = Some(head.to_owned());
            } else if let Some(branch) = field.strip_prefix("branch refs/heads/") {
                r.branch = Some(branch.to_owned());
            } else if field == "detached" {
                r.detached = true;
            } else if let Some(rest) = field.strip_prefix("locked") {
                r.locked = Some(rest.get(1..).unwrap_or_default().to_owned());
            } else if field.starts_with("prunable") {
                r.prunable = true;
            }
        }
    }
    rows.extend(row);
    Ok(rows)
}

/// `defaultBranchRef`: mesa.yaml's worktrees.base over the profile's, else origin's default
/// branch, else the branch the root is on. A mesa.yaml Rust cannot read goes to the original.
pub(crate) fn default_branch(call: &Call, project: &str, root: &str) -> Option<Option<String>> {
    let config = crate::config::loaded(call).ok()?;
    let registry =
        crate::projects::registry(Path::new(&crate::profile::path_of(call, "registry")))?;
    let dir = registry.iter().find(|e| e["name"] == project)?["path"]
        .as_str()?
        .to_owned();
    let file = crate::projects::project(&dir)?;
    let base = file["worktrees"]["base"]
        .as_str()
        .or(config["worktrees"]["base"].as_str());
    if let Some(base) = base {
        return Some(Some(base.to_owned()));
    }
    let ask = |args: &[&str]| -> Option<Option<String>> {
        Some(match git(root, args)? {
            Ok(out) => Some(crate::schema::js_trim(&out).to_owned()).filter(|s| !s.is_empty()),
            Err(()) => None,
        })
    };
    Some(
        match ask(&["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"])? {
            Some(found) => Some(found),
            None => ask(&["symbolic-ref", "--short", "-q", "HEAD"])?,
        },
    )
}

/// `withDetails` for one readable row.
fn details(row: &mut Value, base: Option<&str>) -> Option<()> {
    let path = row["path"].as_str()?.to_owned();
    if let Ok(status) = git(
        &path,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )? {
        row["changes"] = count_changes(&status);
    }
    if let (Some(base), Some(head), false) = (base, row["head"].as_str(), row["main"] == true) {
        let range = format!("{base}..{head}");
        if let Ok(out) = git(&path, &["rev-list", "--count", &range])? {
            let trimmed = crate::schema::js_trim(&out);
            // Number(''): 0; anything else not a count is NaN, left out.
            if trimmed.is_empty() {
                row["ahead"] = json!(0);
            } else if let Ok(n) = trimmed.parse::<u64>() {
                row["ahead"] = json!(n);
            } else {
                return None;
            }
        }
    }
    if row["main"] != true
        && let Ok(meta) = std::fs::metadata(&path)
    {
        let ms = meta
            .created()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis() as i64;
        row["createdAt"] = json!(crate::state::iso(ms));
    }
    if let Some(operation) = operation(&path)? {
        row["operation"] = json!(operation);
    }
    Some(())
}

/// `countChanges` of `git status --porcelain=v1 -z`.
fn count_changes(status: &str) -> Value {
    let (mut staged, mut modified, mut untracked) = (0, 0, 0);
    let fields: Vec<&str> = status.split('\0').collect();
    let mut i = 0;
    while i < fields.len() {
        let field = fields[i].as_bytes();
        if field.len() >= 3 {
            let (x, y) = (field[0], field[1]);
            if x == b'?' && y == b'?' {
                untracked += 1;
            } else {
                staged += usize::from(x != b' ');
                modified += usize::from(y != b' ');
            }
            if x == b'R' || x == b'C' {
                i += 1;
            }
        }
        i += 1;
    }
    json!({"staged": staged, "modified": modified, "untracked": untracked})
}

/// `operationIn`: the rebase, merge or cherry-pick stopped in the checkout, by git's marks.
fn operation(cwd: &str) -> Option<Option<&'static str>> {
    let Ok(dir) = git(cwd, &["rev-parse", "--absolute-git-dir"])? else {
        return Some(None);
    };
    let dir = Path::new(crate::schema::js_trim(&dir));
    if dir.join("rebase-apply/applying").exists() {
        return Some(None);
    }
    let marks: [(&str, &[&str]); 3] = [
        ("rebase", &["rebase-merge", "rebase-apply"]),
        ("merge", &["MERGE_HEAD"]),
        ("cherry-pick", &["CHERRY_PICK_HEAD"]),
    ];
    Some(
        marks
            .iter()
            .find(|(_, m)| m.iter().any(|f| dir.join(f).exists()))
            .map(|(op, _)| *op),
    )
}

#[cfg(test)]
mod tests {
    use super::count_changes;
    use serde_json::json;

    #[test]
    fn counts_a_rename_once() {
        let status = "M  a\0R  new\0old\0?? n\0 M b\0";
        assert_eq!(
            count_changes(status),
            json!({"staged": 2, "modified": 1, "untracked": 1})
        );
    }
}
