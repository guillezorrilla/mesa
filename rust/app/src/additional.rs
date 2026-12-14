//! A session's additional projects (sessions/start/additional.ts; CONTEXT.md, Additional project):
//! the other projects `mesa open --with` names, each checked before any git write, then given its
//! own worktree on the session's branch, which the agent gets as an extra folder.

use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::dispatch::Call;
use crate::launch::Refusal;

/// One additional project's start: its worktree as planned, and the skills linked into it.
pub struct Extra {
    pub project: String,
    pub planned: crate::worktree_create::Planned,
    pub skills: Option<crate::skills::Linker>,
}

/// `additionalDirs`: the folders the agent works in besides its own.
pub fn dirs(r: &Map<String, Value>) -> Vec<String> {
    r.get("additional")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| a["worktree"]["path"].as_str().map(str::to_owned))
        .collect()
}

/// `additionalProjects`: each name another project than `primary`, named once and registered,
/// its mesa.yaml restored when gone, and the top of a git repository; `None` for the original
/// (a setup to approve, git that does not answer).
pub fn check(call: &Call, primary: &str, names: &[&str]) -> Option<Result<(), ExitCode>> {
    let json = call.json;
    for (i, name) in names.iter().enumerate() {
        let message = if *name == primary {
            format!("{name} is the session's own project: drop --with {name}")
        } else if names[..i].contains(name) {
            format!("--with {name} is given twice")
        } else {
            if let Err(code) = crate::session_goals::registered(call, name) {
                return Some(Err(code));
            }
            continue;
        };
        return Some(Err(crate::output::usage_error(json, &message)));
    }
    for name in names {
        let dir = match crate::open_session::project(call, name)? {
            Ok((dir, _)) => dir,
            Err(code) => return Some(Err(code)),
        };
        // requireGitTop: git that does not answer is core's error.
        let ran = match crate::git::command(&dir, &["rev-parse", "--show-prefix"], 5) {
            Ok(ran) => ran,
            Err(failed) => return Some(Err(failed.print(json))),
        };
        let message = if !ran.ok {
            format!(
                "{dir} is not a git repository: {}",
                ran.detail().unwrap_or_default()
            )
        } else if !ran.stdout.trim().is_empty() {
            format!(
                "{dir} is below the top folder of its git repository: --branch needs a project at the top"
            )
        } else {
            continue;
        };
        return Some(Err(crate::output::usage_error(json, &message)));
    }
    Some(Ok(()))
}

/// Each project's worktree on `branch` from `base`, planned (createWorktree's checks), with its
/// skills; core's refusal for the first that cannot be made.
pub fn plan(
    call: &Call,
    config: &Value,
    names: &[&str],
    branch: &str,
    base: Option<&str>,
) -> Option<Result<Vec<Extra>, Refusal>> {
    let mut extras = Vec::new();
    for name in names {
        let planned = match crate::worktree_create::plan(call, config, name, branch, base)? {
            Ok(planned) => planned,
            Err(refusal) => return Some(Err(refusal)),
        };
        let skills = Some(crate::skills::linker(call, name)?);
        extras.push(Extra {
            project: (*name).to_owned(),
            planned,
            skills,
        });
    }
    Some(Ok(extras))
}

/// `record` with `project`'s new worktree added to its additional projects.
pub fn added(record: &mut Map<String, Value>, project: &str, worktree: Value) {
    let mut list = record
        .get("additional")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    list.push(serde_json::json!({"project": project, "worktree": worktree}));
    record.insert("additional".into(), Value::Array(list));
}
