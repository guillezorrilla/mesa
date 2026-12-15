//! `mesa git discard` (git/discard.ts `discardGitChanges`): changes thrown away, a tracked file
//! back to HEAD in index and work tree, an untracked one deleted; nothing without `--yes`, or
//! when any path is refused.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::sessions::window::tmux::Failed;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let checkout = match crate::git::command::selected_checkout(call, call.one("project")?)? {
        Ok(checkout) => checkout,
        Err(code) => return Some(code),
    };
    let paths: Vec<&str> = call.rest("paths").iter().map(String::as_str).collect();
    let all = call.values.given("all");
    let yes = call.values.given("yes");
    Some(match discard(&checkout, &paths, all, yes) {
        Ok(discarded) => {
            let text = discarded
                .iter()
                .map(|f| {
                    let done = if f["untracked"] == true {
                        "deleted"
                    } else {
                        "discarded"
                    };
                    format!("{done} {}", f["path"].as_str().unwrap_or_default())
                })
                .collect::<Vec<_>>()
                .join("\n");
            let data = json!({"checkout": checkout, "discarded": discarded});
            crate::receipts::write::recorded(json, data, &text, (Value::Null, None))
        }
        Err(failed) => failed.print(json),
    })
}

fn untracked(change: &Value) -> bool {
    change["index"] == "?"
}

/// readGitStatus's changes, `pickChanges`, then the restore and the clean.
fn discard(checkout: &Value, paths: &[&str], all: bool, yes: bool) -> Result<Vec<Value>, Failed> {
    let cwd = checkout["path"].as_str().unwrap_or_default();
    let usage = |m: String| Failed::new("usage", m);
    let status = crate::git::command::command(
        cwd,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        5,
    )?;
    if !status.ok {
        let detail = status.detail().unwrap_or_default();
        return Err(usage(format!("cannot read Git status: {detail}")));
    }
    if all == !paths.is_empty() {
        return Err(usage(
            "name the paths to discard, or pass --all, not both".into(),
        ));
    }
    // One change per path, a tracked one first (deleted in the index and back as untracked).
    let mut changes = crate::git::command::changes(&status.stdout);
    changes.sort_by_key(untracked);
    let mut by_path: Vec<Value> = Vec::new();
    for change in changes {
        if !by_path.iter().any(|c| c["path"] == change["path"]) {
            by_path.push(change);
        }
    }
    let picked: Vec<Value> = if all {
        by_path
    } else {
        let mut wanted: Vec<String> = Vec::new();
        for path in paths {
            let path = git_path::port::relative_file_path((*path).to_owned()).map_err(usage)?;
            if !wanted.contains(&path) {
                wanted.push(path);
            }
        }
        let mut picked = Vec::new();
        for path in wanted {
            let Some(change) = by_path.iter().find(|c| c["path"] == path.as_str()) else {
                return Err(usage(format!("{path} has no changes to discard")));
            };
            picked.push(change.clone());
        }
        picked
    };
    if picked.is_empty() {
        return Err(usage("no changes to discard".into()));
    }
    let name = |c: &Value| c["path"].as_str().unwrap_or_default().to_owned();
    let conflicted: Vec<String> = picked
        .iter()
        .filter(|c| c["conflicted"] == true)
        .map(name)
        .collect();
    if !conflicted.is_empty() {
        let verb = if conflicted.len() > 1 { "are" } else { "is" };
        return Err(usage(format!(
            "{} {verb} conflicted; resolve the conflict with Resolve with AI (mesa git resolve) instead of discarding it",
            conflicted.join(", ")
        )));
    }
    // Every path is checked before git runs, so a refused one changes nothing.
    let literal = |p: &str| {
        git_path::port::relative_file_path(p.to_owned())
            .map(|p| format!(":(literal){p}"))
            .map_err(usage)
    };
    let mut restore = Vec::new();
    let mut clean = Vec::new();
    for change in &picked {
        if untracked(change) {
            clean.push(literal(&name(change))?);
        } else {
            restore.push(literal(&name(change))?);
            if let Some(old) = change["oldPath"].as_str() {
                restore.push(literal(old)?);
            }
        }
    }
    if !yes {
        let deleted: Vec<String> = picked.iter().filter(|c| untracked(c)).map(name).collect();
        let all: Vec<String> = picked.iter().map(name).collect();
        let untracked_part = if deleted.is_empty() {
            String::new()
        } else {
            format!("; untracked files are deleted: {}", deleted.join(", "))
        };
        return Err(usage(format!(
            "discarding throws away the changes to {}{untracked_part}. Nothing was changed; pass --yes to discard",
            all.join(", ")
        )));
    }
    if !restore.is_empty() {
        let mut args = vec!["restore", "--staged", "--worktree", "--source=HEAD", "--"];
        args.extend(restore.iter().map(String::as_str));
        crate::git::command::must(cwd, &args, "cannot discard changes", 5)?;
    }
    if !clean.is_empty() {
        let mut args = vec!["clean", "-f", "--"];
        args.extend(clean.iter().map(String::as_str));
        crate::git::command::must(cwd, &args, "cannot delete untracked files", 5)?;
    }
    Ok(picked
        .iter()
        .map(|c| {
            let mut file = json!({"path": c["path"]});
            if let Some(old) = c.get("oldPath") {
                file["oldPath"] = old.clone();
            }
            file["untracked"] = json!(untracked(c));
            file
        })
        .collect())
}
