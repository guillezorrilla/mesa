//! `mesa diff` (sessions/service/inspect.ts `diff` over git/branch-diff.ts `readSessionDiff`):
//! everything a session's checkout holds that its base lacks, read from the top of the folder its
//! agent works in (readings.ts `workingFolder`), against `--base`, else its worktree's recorded
//! base while it is on its branch, else the project's default (worktrees/base.ts).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::branch_diff::Refusal;
use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let (mut data, patch) = match read(call, call.one("session")?, call.values.value("base"))? {
        Ok(read) => read,
        Err(code) => return Some(code),
    };
    data["rows"] = Value::Array(crate::git::diff_rows(&patch)?);
    let ahead = data["ahead"].as_f64()?;
    let commits = crate::js_json::number_text(ahead);
    let plural = if ahead == 1.0 { "" } else { "s" };
    let base = data["base"].as_str()?;
    let text = format!("{commits} commit{plural} since {base}\n{patch}");
    Some(say_data(call.json, &data, &text))
}

/// inspect.ts `diff`: the session's diff against `base` (or its own), without its rows, and the
/// patch; `Err` once the refusal is said.
pub fn read(
    call: &Call,
    id: &str,
    base: Option<&str>,
) -> Option<Result<(Value, String), ExitCode>> {
    let json = call.json;
    let dir = crate::profile::path(call, "sessions")?;
    let (r, project, folder) = match crate::merge::working_folder(Path::new(&dir), id)? {
        Ok(found) => found,
        Err(failed) => return Some(Err(failed.print(json))),
    };
    // ctx.open(), then readSessionDiff.
    if let Err(code) = crate::config::open(call)? {
        return Some(Err(code));
    }
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let no_project = || {
        let message = format!("no project named {project}; see mesa projects");
        Some(Err(fail(json, "not_found", &message)))
    };
    let folder = folder.map(
        |f| match crate::git::git(&f, &["rev-parse", "--show-toplevel"]) {
            Some(Ok(top)) => crate::schema::js_trim(&top).to_owned(),
            _ => f,
        },
    );
    // sessionDiffBase, when no --base: the recorded base, else defaultBranchRef.
    let base = match base {
        Some(base) => Some(base.to_owned()),
        None => {
            let worktree = &r["worktree"];
            let mut recorded = None;
            if worktree.is_object() && worktree["path"].as_str() == folder.as_deref() {
                let on = match crate::git::current_branch(worktree["path"].as_str()?) {
                    Ok(on) => on,
                    Err(failed) => return Some(Err(failed.print(json))),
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
                    crate::worktrees::default_branch(call, &project, entry["path"].as_str()?)?
                }
            }
        }
    };
    // readBranchDiff: findProject, the checkout resolved, then a base to compare with.
    let Some(entry) = registry.iter().find(|e| e["name"] == project.as_str()) else {
        return no_project();
    };
    let checkout = match crate::git::resolve_checkout(&registry, &project, folder.as_deref()) {
        Ok(checkout) => checkout,
        Err(failed) => return Some(Err(failed.print(json))),
    };
    let base = match base {
        Some(base) => base,
        None => crate::worktrees::default_branch(call, &project, entry["path"].as_str()?)?
            .unwrap_or_default(),
    };
    if base.is_empty() {
        let message = format!("{project} has no default branch to compare with");
        return Some(Err(usage_error(json, &message)));
    }
    let diff = match crate::branch_diff::read(&checkout, &base)? {
        Ok(diff) => diff,
        Err(Refusal::Usage(message)) => return Some(Err(usage_error(json, &message))),
        Err(Refusal::Failed(failed)) => return Some(Err(failed.print(json))),
    };
    let root = std::fs::canonicalize(entry["path"].as_str()?).ok()?;
    let registered = Path::new(&checkout) == root;
    let ahead = crate::js_json::number(diff.ahead);
    let data = json!({
        "checkout": {"project": project, "path": checkout, "registered": registered},
        "branch": diff.branch,
        "base": base,
        "mergeBase": diff.merge_base,
        "ahead": ahead,
        "omitted": diff.omitted,
    });
    Some(Ok((data, diff.patch)))
}
