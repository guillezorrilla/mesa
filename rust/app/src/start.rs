//! The refusals `mesa open` and `mesa worker` give before a session starts, in core's order
//! (sessions/start/open.ts): flags that do not go together, the goal, the profile, the session it
//! waits on, a worker's parent, the project, and its agent's binary. Outside a Mesa window and with
//! the flags this follows; anything else, and every start, goes to the original.

use std::path::Path;
use std::process::ExitCode;

use crate::dispatch::Call;
use crate::output::{fail, usage_error};

/// The flags whose checks this copies; any other leaves the call to the original.
const FOLLOWED: [&str; 6] = ["goal", "branch", "worktree", "with", "after", "agent"];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let worker = call.name == "worker";
    // A planned task: the CLI's check, then tasks.start claims it, which needs it in tasks.json.
    if worker && call.values.given("task") {
        if call.one("task").is_some() {
            return Some(usage_error(
                json,
                "pass a task text or --task <id>, not both",
            ));
        }
        let file = crate::profile::path(call, "tasks")?;
        return crate::task_file::unknown(call, Path::new(&file), call.values.value("task")?);
    }
    if crate::profile::window_id().is_some() {
        return None;
    }
    let goal = if worker {
        let Some(task) = call.one("task") else {
            let message = "say what the worker does, or start a planned task with --task <id>";
            return Some(usage_error(json, message));
        };
        // model and effort are checked after the parent; agent, branch, parent and view before.
        if ["agent", "branch", "parent", "view"]
            .iter()
            .any(|f| call.values.given(f))
        {
            return None;
        }
        Some(task)
    } else {
        let own = |f: &&str| FOLLOWED.contains(f) || ["json", "profile"].contains(f);
        if !call.values.names().iter().all(own) {
            return None;
        }
        call.values.value("goal")
    };
    let project = call.one("project").filter(|p| !p.is_empty());
    let given = |flag: &str| call.values.given(flag);
    let with = given("with");
    let worktree = given("worktree") || worker || (with && !given("branch"));
    // validateOpenInput, then readGoal: the first refusal is the one given.
    let refused = if worktree && given("branch") {
        Some("pass --worktree or --branch, not both")
    } else if project.is_none() {
        Some("pass a project or --general, not both")
    } else if worker && project == Some("__mesa_general__") {
        Some("a worker needs a project with a repository, not General")
    } else if goal.is_some_and(|g| crate::schema::js_trim(g).is_empty()) {
        Some("the goal is empty")
    } else {
        None
    };
    if let Some(message) = refused {
        return Some(usage_error(json, message));
    }
    let project = project?;
    // The recorded action: openDeps() opens the profile first.
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if let Some(after) = call.values.value("after") {
        if crate::profile::has_record(call, after)? {
            return None;
        }
        let message = format!("no session {after} to wait on; see mesa sessions");
        return Some(fail(json, "not_found", &message));
    }
    if worker {
        let message = "mesa worker runs inside a Mesa window; outside one pass --parent <id>";
        return Some(usage_error(json, message));
    }
    // launchProject: the entry, its mesa.yaml put back when missing (a write), then read.
    if let Err(code) = crate::projects::registered(call, project)? {
        return Some(code);
    }
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let dir = registry.iter().find(|e| e["name"] == project)?["path"].as_str()?;
    let read = crate::projects::project(dir)?;
    let agent = call
        .values
        .value("agent")
        .or_else(|| read["agent"].as_str())
        .or_else(|| config["defaultAgent"].as_str())?;
    agent_refusal(json, agent)
}

/// `launchAgent` then `readyAgent` in sessions/start/launch.ts: an agent Mesa does not know, or
/// one whose binary is not on PATH, is refused; `None` when it can start, for the original.
pub fn agent_refusal(json: bool, agent: &str) -> Option<ExitCode> {
    let (binary, install) = match agent {
        "claude" => ("claude", "install with `brew install --cask claude-code`"),
        "codex" => ("codex", "install with `brew install --cask codex`"),
        "antigravity" => (
            "agy",
            "see https://antigravity.google/docs/cli/install/ to install",
        ),
        _ => {
            let message = format!("unknown agent {agent}; agents are claude, codex, antigravity");
            return Some(fail(json, "agent_unavailable", &message));
        }
    };
    if crate::which::on_path(binary) {
        return None;
    }
    let message = format!("{agent} not found on PATH; {install}");
    Some(fail(json, "agent_unavailable", &message))
}
