//! The refusals `mesa open` and `mesa worker` give before a session starts, in core's order
//! (sessions/service/lifecycle.ts `open`, then sessions/start/open.ts `openSession`): flags that do
//! not go together (validateOpenInput), the goal (readGoal), the profile, a terminal's project, the
//! session it waits on, the parent named, a worker's parent, the project, and its agent's binary.
//! A start from an item checks it first (imports.rs). Outside a Mesa window; a goal file, a
//! checkout, a parent or queue that is there, an item imported first, and every start go to the
//! original.

use std::path::Path;
use std::process::ExitCode;

use crate::dispatch::Call;
use crate::output::{fail, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let worker = call.name == "worker";
    if !worker {
        // --attach (requireTty) and --as (ticketStartOf) in the CLI, then itemSessions.open's
        // checks, all before the profile opens; then the item's goal, the start's own.
        let given = |flag: &str| call.values.given(flag);
        if given("attach") {
            return None;
        }
        if call
            .values
            .value("as")
            .is_some_and(|kind| !["session", "investigate", "goal"].contains(&kind))
        {
            return Some(usage_error(json, "--as must be session, investigate, goal"));
        }
        let from = given("from");
        let refused = if !from {
            (given("no-notes") || given("exact-goal") || given("as"))
                .then_some("--no-notes, --exact-goal and --as need --from")
        } else if given("exact-goal") && given("as") {
            Some("pass --exact-goal or --as, not both")
        } else if given("goal-file") {
            Some("pass --from or --goal-file, not both")
        } else if call.one("project").is_none() || given("general") || given("terminal") {
            Some("--from needs a project, and cannot use --general or --terminal")
        } else {
            None
        };
        if let Some(message) = refused {
            return Some(usage_error(json, message));
        }
    }
    // The goal a start from an imported item gets; one imported first is the original's.
    let from_goal = if !worker && call.values.given("from") {
        match crate::imports::open_goal(call)? {
            Ok(goal) => Some(goal),
            Err(code) => return Some(code),
        }
    } else {
        None
    };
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
    let given = |flag: &str| call.values.given(flag);
    let value = |flag: &str| call.values.value(flag);
    // Truthy as JS reads a string flag: given and not empty.
    let set = |flag: &str| value(flag).is_some_and(|v| !v.is_empty());
    let goal = if worker {
        let Some(task) = call.one("task") else {
            let message = "say what the worker does, or start a planned task with --task <id>";
            return Some(usage_error(json, message));
        };
        Some(task)
    } else if let Some(goal) = &from_goal {
        goal.as_deref()
    } else {
        value("goal")
    };
    let project = call.one("project").filter(|p| !p.is_empty());
    let general = !worker && given("general");
    let terminal = !worker && given("terminal");
    let extra = given("with");
    // workerOpen: a worktree Mesa names unless --branch; lifecycle's `named` for open.
    let worktree = if worker {
        !given("branch")
    } else {
        given("worktree") || (extra && !given("branch"))
    };
    let agent = value("agent");
    let worker_agent = |a: &str| a == "claude" || a == "codex";
    let view = value("view");
    let model = given("model") || given("effort");
    // validateOpenInput, then readGoal: the first refusal is the one given.
    let refused: Option<String> = if worktree && given("branch") {
        Some("pass --worktree or --branch, not both".into())
    } else if given("checkout") && (worktree || given("branch") || extra || general || set("after"))
    {
        Some("--checkout cannot use --worktree, --branch, --with, --general, or --after".into())
    } else if project.is_some() == general {
        Some("pass a project or --general, not both".into())
    } else if extra && (general || terminal) {
        Some(
            "--with cannot use --general or --terminal: a session across projects runs an agent"
                .into(),
        )
    } else if general && (set("branch") || worktree || set("base") || set("after")) {
        Some("General sessions cannot use --branch, --base, or --after".into())
    } else if given("base") && !given("branch") && !worktree {
        Some("--base needs --branch".into())
    } else if worker && (project.is_none() || project == Some("__mesa_general__")) {
        Some("a worker needs a project with a repository, not General".into())
    } else if let Some(a) = agent.filter(|a| worker && !worker_agent(a)) {
        Some(format!(
            "a worker runs an agent whose turns report back, not {a}"
        ))
    } else if let Some(mode) = value("mode").filter(|m| *m != "plan") {
        Some(format!("unknown session mode {mode}; use plan"))
    } else if terminal
        && (set("agent")
            || set("goal")
            || set("after")
            || set("mode")
            || given("background")
            || model)
    {
        Some(
            "--terminal cannot use --agent, --goal, --after, --mode, --model, --effort, or --background"
                .into(),
        )
    } else if given("run") && !terminal {
        Some("--run needs --terminal".into())
    } else if let Some(v) = view.filter(|v| !["terminal", "structured"].contains(v)) {
        Some(format!("unknown view {v}; use terminal or structured"))
    } else if view == Some("structured") && (terminal || given("background")) {
        Some("--view structured cannot use --terminal or --background".into())
    } else if given("no-parent") && given("parent") {
        Some("pass --parent or --no-parent, not both".into())
    } else if goal.is_some() && given("goal-file") {
        Some("pass --goal or --goal-file, not both".into())
    } else if goal.is_some_and(|g| crate::schema::js_trim(g).is_empty()) {
        Some("the goal is empty".into())
    } else if goal.is_some_and(|g| g.starts_with('-')) {
        Some("a goal cannot start with -: claude would read it as a flag".into())
    } else {
        None
    };
    if let Some(message) = refused {
        return Some(usage_error(json, &message));
    }
    // readTextFile's checks, and checkoutWorktree, are the original's.
    if given("goal-file") || given("checkout") {
        return None;
    }
    // The recorded action: openDeps() opens the profile first.
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // openSession: a terminal's project first (launchProject), then its parent.
    if terminal && let Some(p) = project {
        if let Err(code) = crate::projects::registered(call, p)? {
            return Some(code);
        }
        project_file(call, p)?;
    }
    if !terminal && let Some(after) = value("after") {
        if crate::profile::has_record(call, after)? {
            return None;
        }
        let message = format!("no session {after} to wait on; see mesa sessions");
        return Some(fail(json, "not_found", &message));
    }
    // parentOf: a parent named must be a session here; a worker's must be alive and a nesting
    // check reads every record, so one that is there is the original's.
    if let Some(parent) = value("parent") {
        if crate::profile::has_record(call, parent)? {
            return None;
        }
        let message =
            format!("no session {parent} to be the parent; see mesa sessions, or pass --no-parent");
        return Some(fail(json, "not_found", &message));
    }
    if worker {
        let message = "mesa worker runs inside a Mesa window; outside one pass --parent <id>";
        return Some(usage_error(json, message));
    }
    // A terminal's command and window are the original's.
    if terminal {
        return None;
    }
    // launchProject (General has none), then launchAgent.
    let read = match project {
        None => serde_json::Value::Null,
        Some(p) => {
            if let Err(code) = crate::projects::registered(call, p)? {
                return Some(code);
            }
            project_file(call, p)?
        }
    };
    let agent = agent
        .or_else(|| read["agent"].as_str())
        .or_else(|| config["defaultAgent"].as_str())?;
    agent_refusal(json, agent)
}

/// The registered project's mesa.yaml as `launchProject` reads it; a missing one (it is written
/// back) or one Rust cannot read is `None`, the original's.
fn project_file(call: &Call, project: &str) -> Option<serde_json::Value> {
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let dir = registry.iter().find(|e| e["name"] == project)?["path"].as_str()?;
    crate::projects::project(dir)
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
