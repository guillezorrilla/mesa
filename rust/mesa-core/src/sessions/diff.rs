//! `mesa diff` (sessions/service/inspect.ts `diff` over git/branch-diff.ts `readSessionDiff`):
//! everything a session's checkout holds that its base lacks, read from the top of the folder its
//! agent works in (readings.ts `workingFolder`), against `--base`, else its worktree's recorded
//! base while it is on its branch, else the project's default (worktrees/base.ts).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::git::branch_diff::Refusal;
use crate::git::command::Look;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let look = Look {
        full: call.values.given("full"),
        ignore_space: call.values.given("ignore-whitespace"),
        ..Default::default()
    };
    let base = call.values.value("base");
    let (mut data, patch) = match read(call, call.arg("session"), base, &look) {
        Ok(read) => read,
        Err(code) => return Some(code),
    };
    // A patch diff-lines cannot align shows no rows; its text is still printed.
    data["rows"] = Value::Array(crate::git::command::diff_rows(&patch).unwrap_or_default());
    let ahead = data["ahead"].as_f64().unwrap_or_default();
    let commits = crate::shared::formats::js_json::number_text(ahead);
    let plural = if ahead == 1.0 { "" } else { "s" };
    let base = data["base"].as_str().unwrap_or_default();
    let text = format!("{commits} commit{plural} since {base}\n{patch}");
    Some(say_data(call.json, &data, &text))
}

/// inspect.ts `diff`: the session's diff against `base` (or its own), without its rows, and the
/// patch; `Err` once the refusal is said.
pub fn read(
    call: &Call,
    id: &str,
    base: Option<&str>,
    look: &Look,
) -> Result<(Value, String), ExitCode> {
    let json = call.json;
    let dir = crate::profile::context::path_of(call, "sessions");
    // A record that is there but does not read here: what core's read of it throws.
    let unread = || crate::profile::fresh::unread(&Path::new(&dir).join(format!("{id}.json")));
    let (r, project, folder) = match crate::sessions::merge::working_folder(Path::new(&dir), id) {
        Some(Ok(found)) => found,
        Some(Err(failed)) => return Err(failed.print(json)),
        None => return Err(unread().answer(json)),
    };
    // ctx.open(), then readSessionDiff.
    crate::profile::config::loaded(call)?;
    let file = crate::profile::context::path_of(call, "registry");
    let registry = match crate::projects::registry::registry_read(Path::new(&file)) {
        Ok(registry) => registry,
        Err(failure) => return Err(failure.answer(json)),
    };
    let no_project = || {
        let message = format!("no project named {project}; see mesa projects");
        Err(fail(json, "not_found", &message))
    };
    let folder =
        folder.map(
            |f| match crate::git::command::git(&f, &["rev-parse", "--show-toplevel"]) {
                Some(Ok(top)) => crate::shared::formats::schema::js_trim(&top).to_owned(),
                _ => f,
            },
        );
    // sessionDiffBase, when no --base: the recorded base, else defaultBranchRef.
    let base = match base {
        Some(base) => Some(base.to_owned()),
        None => {
            let worktree = &r["worktree"];
            let mut recorded = None;
            if let Some(path) = worktree["path"].as_str()
                && worktree.is_object()
                && Some(path) == folder.as_deref()
            {
                let on = match crate::git::command::current_branch(path) {
                    Ok(on) => on,
                    Err(failed) => return Err(failed.print(json)),
                };
                if on.as_deref() == worktree["branch"].as_str() {
                    recorded = worktree["base"].as_str().map(str::to_owned);
                }
            }
            match recorded {
                Some(base) => Some(base),
                None => {
                    let Some(entry) = registry.iter().find(|e| e["name"] == project.as_str())
                    else {
                        return no_project();
                    };
                    let root = entry["path"].as_str().unwrap_or_default();
                    match crate::worktrees::list::default_ref(call, &project, root) {
                        Ok(base) => base,
                        Err(failed) => return Err(failed.print(json)),
                    }
                }
            }
        }
    };
    // readBranchDiff: findProject, the checkout resolved, then a base to compare with.
    let Some(entry) = registry.iter().find(|e| e["name"] == project.as_str()) else {
        return no_project();
    };
    let checkout =
        match crate::git::command::resolve_checkout(&registry, &project, folder.as_deref()) {
            Ok(checkout) => checkout,
            Err(failed) => return Err(failed.print(json)),
        };
    let root = entry["path"].as_str().unwrap_or_default();
    let base = match base {
        Some(base) => base,
        None => match crate::worktrees::list::default_ref(call, &project, root) {
            Ok(base) => base.unwrap_or_default(),
            Err(failed) => return Err(failed.print(json)),
        },
    };
    if base.is_empty() {
        let message = format!("{project} has no default branch to compare with");
        return Err(usage_error(json, &message));
    }
    let diff = match crate::git::branch_diff::read(&checkout, &base, look) {
        Some(Ok(diff)) => diff,
        Some(Err(Refusal::Usage(message))) => return Err(usage_error(json, &message)),
        Some(Err(Refusal::Failed(failed))) => return Err(failed.print(json)),
        // Git that does not answer (a timeout, output that is not UTF-8).
        None => return Err(fail(json, "internal", "git did not answer within 5 s")),
    };
    let registered = match std::fs::canonicalize(root) {
        Ok(real) => Path::new(&checkout) == real,
        Err(e) => {
            let message = crate::shared::state::node_error(&e, "realpath", root);
            return Err(fail(json, "internal", &message));
        }
    };
    let ahead = crate::shared::formats::js_json::number(diff.ahead);
    let data = json!({
        "checkout": {"project": project, "path": checkout, "registered": registered},
        "branch": diff.branch,
        "base": base,
        "mergeBase": diff.merge_base,
        "ahead": ahead,
        "omitted": diff.omitted,

    });
    Ok((data, diff.patch))
}
