//! `mesa worktrees apply` (worktrees/apply.ts `applyWorktreeAction`, through service.ts
//! `apply`): the action a preview showed, once its token still matches what the worktree is now
//! (worktrees/preview.rs); a remove's teardown first, then Git's remove, a recycle's reset to the
//! default branch, a trash's move into the profile's recycle/, or a cleanup's prune. Its spec
//! keeps no receipt, so the result says `receipt: null`.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, usage_error};
use crate::worktrees::preview::{present, preview, words};

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(apply(call).unwrap_or_else(|code| code))
}

fn apply(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let (project, action) = (call.arg("project"), call.flag("action"));
    if call.values.given("stale") {
        return crate::worktrees::cleanup::batch::apply(call);
    }
    let (preview, root) = preview(call, project, action, call.one("checkout"))?;
    if preview["token"] != call.flag("token") {
        return Err(usage_error(
            json,
            "worktree changed since preview; inspect it again",
        ));
    }
    let forced = call.values.given("force") && preview["forceable"] == true;
    if preview["allowed"] != true && !forced {
        return Err(usage_error(json, &words(&preview["reasons"]).join("; ")));
    }
    let paths = words(&preview["paths"]);
    let path = paths.first().cloned().unwrap_or_default();
    let branch = preview.get("branch").cloned();
    let mut result = Map::new();
    result.insert("action".into(), json!(action));
    let mut put = |key: &str, v: Value| {
        result.insert(key.into(), v);
    };
    let git = |cwd: &str, args: &[&str]| -> Result<String, Failure> {
        Ok(crate::git::command::must(
            cwd,
            args,
            &format!("git {} failed", args[0]),
            60,
        )?)
    };
    let mut warning = None;
    match action {
        "cleanup" => {
            git(&root, &["worktree", "prune", "--expire", "now"]).map_err(|f| f.answer(json))?;
            let rows = crate::worktrees::list::inventory(call, project)?.rows;
            let remaining: Vec<String> = rows
                .iter()
                .filter_map(|r| r["path"].as_str())
                .filter(|p| paths.iter().any(|x| x == p))
                .map(str::to_owned)
                .collect();
            let pruned: Vec<&String> = paths.iter().filter(|p| !remaining.contains(p)).collect();
            if !remaining.is_empty() {
                let n = remaining.len();
                warning = Some(format!(
                    "{n} stale worktree registrations remain; inspect them again"
                ));
            }
            put("paths", json!(pruned));
            put("remaining", json!(remaining));
        }
        "remove" => {
            let force = if forced { Past::Force } else { Past::Nothing };
            for (key, v) in remove(call, project, &root, &preview, force)? {
                put(&key, v);
            }
        }
        "recycle" => {
            let base = preview["base"].as_str().unwrap_or_default();
            // The newest default branch, fetched first; offline, the one already fetched.
            let fetched = !base.starts_with("origin/")
                || crate::git::command::command(&root, &["fetch", "--prune", "origin"], 60)
                    .map_err(|f| f.print(json))?
                    .ok;
            git(&path, &["switch", "--detach", base]).map_err(|f| f.answer(json))?;
            let delete = call.values.given("delete-branch");
            let mut kept = None;
            if let Some(b) = branch.as_ref().and_then(Value::as_str).filter(|_| delete) {
                // -d, not -D: a branch with work no other ref has stays, and the result says why.
                // From the worktree, now at the base, so merged means merged into the default branch.
                let ran = crate::git::command::command(&path, &["branch", "-d", "--", b], 5)
                    .map_err(|f| f.print(json))?;
                if !ran.ok {
                    kept = Some(ran.detail().unwrap_or_default().to_owned());
                }
            }
            put("paths", json!([path]));
            if let Some(b) = &branch {
                put("branch", b.clone());
            }
            put("base", json!(base));
            if !fetched {
                put("fetchFailed", json!(true));
            }
            if delete && branch.is_some() && kept.is_none() {
                put("branchDeleted", json!(true));
            }
            if let Some(k) = kept {
                put("branchKept", json!(k));
            }
        }
        _ => {
            // trash
            let destination = preview["destination"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            let folder = format!(
                "{}/recycle/{project}",
                crate::profile::context::path_of(call, "root")
            );
            if let Err(e) = std::fs::create_dir_all(&folder) {
                let message = crate::shared::state::node_error(&e, "mkdir", &folder);
                return Err(Failure::internal(message).answer(json));
            }
            if present(&destination) {
                return Err(usage_error(
                    json,
                    "recycle destination appeared; preview again",
                ));
            }
            let args = [
                "worktree",
                "move",
                "--",
                path.as_str(),
                destination.as_str(),
            ];
            if let Err(failure) = git(&root, &args) {
                let state = partial_state(call, project, &path, Some(&destination));
                return Err(usage_error(json, &format!("{}; {state}", failure.message)));
            }
            put("paths", json!([path]));
            put("destination", json!(destination));
            if let Some(b) = branch {
                put("branch", b);
            }
        }
    }
    let changed = result["paths"].as_array().map_or(0, Vec::len);
    let text = format!("{action} changed {changed} worktree registrations");
    Ok(crate::receipts::write::recorded(
        json,
        Value::Object(result),
        &text,
        (Value::Null, warning),
    ))
}

/// What a remove goes past.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Past {
    Nothing,
    /// A finished worktree's ignored files and unpublished commits, as its branch is merged
    /// (worktrees/cleanup/finished.rs); Git itself still refuses a change.
    Merged,
    /// Every local work the preview listed.
    Force,
}

/// How long Git gets to delete a worktree's folder: a large node_modules takes minutes, and a
/// remove killed half way leaves a worktree with files missing.
const REMOVE_SECONDS: u64 = 600;

/// The remove `preview` showed: its teardown first, which must leave the worktree as it was, then
/// Git's remove. The result's `paths`, `branch`, `teardownRan` and `forced`.
pub(crate) fn remove(
    call: &Call,
    project: &str,
    root: &str,
    preview: &Value,
    past: Past,
) -> Result<Map<String, Value>, ExitCode> {
    let json = call.json;
    let path = words(&preview["paths"])
        .first()
        .cloned()
        .unwrap_or_default();
    let teardown = words(&preview["teardown"]);
    // The teardown the preview showed, which its token covers.
    let ran = !teardown.is_empty();
    if ran {
        match crate::worktrees::create::run_script(&path, &teardown, "teardown") {
            Some(Ok(())) => {}
            Some(Err(message)) => return Err(usage_error(json, &message)),
            None => {
                let message = format!("teardown could not run in {path}");
                return Err(Failure::internal(message).answer(json));
            }
        }
        let (after, _) = self::preview(call, project, "remove", Some(&path))?;
        let still =
            after["allowed"] == true || (past != Past::Nothing && after["forceable"] == true);
        let work = |key: &str| after[key].as_array().is_some_and(|a| !a.is_empty());
        let lost =
            (past != Past::Force && work("changes")) || (past == Past::Nothing && work("ignored"));
        if !still || lost {
            let message = format!("teardown ran, but {path} changed; worktree preserved");
            return Err(usage_error(json, &message));
        }
    }
    let mut args = vec!["worktree", "remove"];
    if past == Past::Force {
        args.push("--force");
    }
    args.extend(["--", path.as_str()]);
    if let Err(failed) =
        crate::git::command::must(root, &args, "git worktree failed", REMOVE_SECONDS)
    {
        let prefix = if ran { "teardown ran, but " } else { "" };
        let state = partial_state(call, project, &path, None);
        let message = format!("{prefix}{}; {state}", failed.message);
        return Err(usage_error(json, &message));
    }
    crate::worktrees::marks::forget(call, &path);
    let mut result = Map::new();
    result.insert("paths".into(), json!([path]));
    if let Some(b) = preview.get("branch") {
        result.insert("branch".into(), b.clone());
    }
    result.insert("teardownRan".into(), json!(ran));
    if past == Past::Force {
        result.insert("forced".into(), json!(true));
    }
    Ok(result)
}

/// apply.ts `partialState`: what is left after a Git move or remove that failed part way.
fn partial_state(call: &Call, project: &str, source: &str, destination: Option<&str>) -> String {
    // Git may be unavailable after a partial operation: its refusal is not said.
    let rows = crate::cli::output::quietly(|| crate::worktrees::list::inventory(call, project));
    let registration = match rows {
        Err(_) => "registration unknown".to_owned(),
        Ok(inventory) => inventory
            .rows
            .iter()
            .filter_map(|r| r["path"].as_str())
            .find(|p| *p == source || Some(*p) == destination)
            .map_or("Git has no registration at either path".to_owned(), |p| {
                format!("Git registers {p}")
            }),
    };
    let at = |p: &str| if present(p) { "present" } else { "missing" };
    let moved = destination.map_or(String::new(), |d| format!(", destination {}", at(d)));
    format!("source {}{moved}; {registration}", at(source))
}
