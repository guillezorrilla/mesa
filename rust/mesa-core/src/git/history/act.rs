//! `git checkout`, `git cherry-pick` and `git revert` of one commit in a project's checkout: only
//! on a clean one, and never in the checkout a review session reads a pull request in. A conflict
//! is left as git left it, for the conflict banner and `git resolve`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::git::command::{command, commit_oid, must, operation_in};
use crate::shared::formats::schema::js_trim;

pub const ANSWERED: [&str; 3] = ["git checkout", "git cherry-pick", "git revert"];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let checkout = match crate::git::command::selected_checkout(call, call.arg("project"))? {
        Ok(checkout) => checkout,
        Err(code) => return Some(code),
    };
    Some(act(call, checkout).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn act(call: &Call, checkout: Value) -> Result<ExitCode, Failure> {
    let action = call.name.strip_prefix("git ").unwrap_or_default();
    let cwd = checkout["path"].as_str().unwrap_or_default().to_owned();
    if reviewed(call, &cwd)? {
        let why = format!("{cwd} is a review session's checkout, which stays at its pull request");
        return Err(Failure::usage(why));
    }
    if action == "checkout" {
        crate::git::write::not_held(call, &checkout, &cwd)?;
    }
    if let Some(operation) = operation_in(&cwd)? {
        let why = format!("a {operation} is in progress in {cwd}; finish it first");
        return Err(Failure::usage(why));
    }
    let status = ["status", "--porcelain=v1", "--untracked-files=no"];
    if !must(&cwd, &status, "cannot check the checkout", 15)?.is_empty() {
        let why = format!("{cwd} has uncommitted changes; commit or stash them first");
        return Err(Failure::usage(why));
    }
    let commit = commit_oid(&cwd, call.arg("commit"))
        .ok_or_else(|| Failure::internal("git did not answer within 5 s"))?
        .map_err(Failure::usage)?;
    let parents = must(
        &cwd,
        &["rev-list", "--parents", "--max-count=1", &commit],
        "cannot read the commit",
        5,
    )?;
    // Of a merge, what it brought into the branch it was made on.
    let merge = parents.split_whitespace().count() > 2;
    let mut args = match action {
        "checkout" => vec!["switch", "--detach"],
        "revert" => vec!["revert", "--no-edit"],
        _ => vec!["cherry-pick"],
    };
    if merge && action != "checkout" {
        args.extend(["-m", "1"]);
    }
    args.push(&commit);
    let short = commit.get(..7).unwrap_or(&commit).to_owned();
    let ran = command(&cwd, &args, 60)?;
    let conflicts = !ran.ok && {
        let unmerged = must(
            &cwd,
            &["ls-files", "--unmerged"],
            "cannot read the index",
            15,
        )?;
        !unmerged.is_empty()
    };
    if !ran.ok && !conflicts {
        // Stopped with nothing to resolve, as when the branch has the change already.
        if operation_in(&cwd)?.is_some() {
            // The change is staged when the commit itself was what failed: a hook, or its signing.
            let staged = !command(&cwd, &["diff", "--cached", "--quiet"], 15)?.ok;
            must(
                &cwd,
                &[action, "--abort"],
                &format!("cannot undo the {action}"),
                15,
            )?;
            if !staged {
                let why = format!("{short} changes nothing here, so there is nothing to {action}");
                return Err(Failure::usage(why));
            }
        }
        let why = ran.detail().unwrap_or_default();
        return Err(Failure::usage(format!("cannot {action} {short}: {why}")));
    }
    let head = must(&cwd, &["rev-parse", "HEAD"], "cannot read HEAD", 5)?;
    let data = json!({
        "checkout": checkout,
        "action": action,
        "commit": commit,
        "head": js_trim(&head),
        "conflicts": conflicts,
        "receipt": null,
    });
    let text = match (action, conflicts) {
        (_, true) => format!("the {action} of {short} stopped on conflicts; see mesa git resolve"),
        ("checkout", _) => format!("checked out {short}, on no branch (detached)"),
        ("revert", _) => format!("reverted {short}"),
        _ => format!("cherry-picked {short}"),
    };
    Ok(say_data(call.json, &data, &text))
}

/// Whether a review session has a pull request in the checkout at `cwd`.
pub fn reviewed(call: &Call, cwd: &str) -> Result<bool, Failure> {
    let sessions = crate::profile::context::path_of(call, "sessions");
    Ok(
        crate::sessions::record::store::listed(Path::new(&sessions))?
            .into_iter()
            .map(Value::Object)
            .filter(|r| r["review"].is_object())
            .filter_map(|r| r["worktree"]["path"].as_str().map(str::to_owned))
            .any(|path| crate::sessions::record::holders::real(&path) == cwd),
    )
}
