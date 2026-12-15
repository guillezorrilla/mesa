//! A session's additional projects (sessions/start/additional.ts; CONTEXT.md, Additional project):
//! the other projects `mesa open --with` names, each checked before any git write, then given its
//! own worktree on the session's branch, which the agent gets as an extra folder.

use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::start::launch::Refusal;

/// One additional project's start: its worktree as planned, and the skills linked into it.
pub struct Extra {
    pub project: String,
    pub planned: crate::worktrees::create::Planned,
    pub skills: Option<crate::skills::service::Linker>,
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

/// The worktrees record `r`'s additional projects have already, each with its project's skills
/// (syncSkillsInto); `None` when a project's skills do not read.
pub fn carried(
    call: &Call,
    r: &Map<String, Value>,
) -> Option<Vec<(String, crate::skills::service::Linker)>> {
    r.get("additional")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|a| {
            let path = a["worktree"]["path"].as_str()?.to_owned();
            Some((
                path,
                crate::skills::service::linker(call, a["project"].as_str()?)?,
            ))
        })
        .collect()
}

/// The projects record `r` has an additional worktree in already.
pub fn carried_projects(r: &Map<String, Value>) -> Vec<&str> {
    r.get("additional")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| a["project"].as_str())
        .collect()
}

/// `additionalProjects`: each name another project than `primary`, named once and registered,
/// its mesa.yaml restored when gone, and the top of a git repository; `None` for the original
/// (a setup to approve, git that does not answer).
pub fn check(call: &Call, primary: &str, names: &[&str]) -> Option<Result<(), ExitCode>> {
    Some(checked(call, primary, names).map_err(|failure| failure.answer(call.json)))
}

/// `check` with core's error as a Failure.
pub fn checked(call: &Call, primary: &str, names: &[&str]) -> Result<(), Failure> {
    for (i, name) in names.iter().enumerate() {
        let message = if *name == primary {
            format!("{name} is the session's own project: drop --with {name}")
        } else if names[..i].contains(name) {
            format!("--with {name} is given twice")
        } else {
            crate::projects::registry::registered_failure(call, name)?;
            continue;
        };
        return Err(Failure::new("usage", message));
    }
    for name in names {
        let (dir, _) = crate::sessions::start::open::project_failure(call, name)?;
        // requireGitTop: git that does not answer is core's error.
        let ran = crate::git::command::command(&dir, &["rev-parse", "--show-prefix"], 5)?;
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
        return Err(Failure::new("usage", message));
    }
    Ok(())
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
        let planned = match crate::worktrees::create::plan(call, config, name, branch, base)? {
            Ok(planned) => planned,
            Err(refusal) => return Some(Err(refusal)),
        };
        let skills = Some(crate::skills::service::linker(call, name)?);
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
