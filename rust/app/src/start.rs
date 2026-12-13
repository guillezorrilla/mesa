//! `mesa open` and `mesa worker` (sessions/service/lifecycle.ts `open`, then sessions/start/open.ts
//! `openSession`): the refusals in core's order (validateOpenInput, readGoal, the profile), then
//! the start itself (open_session.rs), a worker's planned task claimed first (task_start.rs). A
//! start from an item (--from) checks the item first (imports.rs) and gives its refusals; its start,
//! an item imported first, --attach and --checkout go to the original.

use std::path::Path;
use std::process::ExitCode;

use crate::dispatch::Call;
use crate::output::{fail, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let worker = call.name == "worker";
    if !worker {
        // --attach (requireTty) and --as (ticketStartOf) in the CLI, then itemSessions.open's
        // checks, all before the profile opens; a start from an item is the original's.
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
    if worker && call.values.given("task") && call.one("task").is_some() {
        let message = "pass a task text or --task <id>, not both";
        return Some(usage_error(json, message));
    }
    // tasks.start's claim checks come first: the task's spec is the worker's goal.
    let task = if worker && call.values.given("task") {
        let file = crate::profile::path(call, "tasks")?;
        let id = call.values.value("task")?;
        match crate::task_start::ready(call, Path::new(&file), id)? {
            Ok(spec) => Some((file, id, spec)),
            Err(code) => return Some(code),
        }
    } else {
        None
    };
    let given = |flag: &str| call.values.given(flag);
    let value = |flag: &str| call.values.value(flag);
    // Truthy as JS reads a string flag: given and not empty.
    let set = |flag: &str| value(flag).is_some_and(|v| !v.is_empty());
    let goal = if let Some((_, _, spec)) = &task {
        Some(spec.as_str())
    } else if worker {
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
    // checkoutWorktree is the original's.
    if given("checkout") {
        return None;
    }
    // readGoal: the goal file, read whole as UTF-8 and checked as --goal is.
    let goal = match value("goal-file") {
        None => goal.map(str::to_owned),
        Some(file) => match goal_file(file) {
            Ok(text) => Some(text),
            Err((code, message)) => return Some(fail(json, code, &message)),
        },
    };
    if let Some(g) = &goal {
        let refused = if crate::schema::js_trim(g).is_empty() {
            Some("the goal is empty")
        } else if g.starts_with('-') {
            Some("a goal cannot start with -: claude would read it as a flag")
        } else if g.contains('\0') {
            Some("the goal holds a NUL byte")
        } else {
            None
        };
        if let Some(message) = refused {
            return Some(usage_error(json, message));
        }
    }
    // The recorded action: openDeps() opens the profile first.
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // lifecycle keeps the item on the record (`from`), which this port does not write yet.
    if from_goal.is_some() {
        return from_refusal(call, &config, project?, agent);
    }
    // lifecycle's `named`: a worktree of its own on a branch Mesa names.
    let branch = if worktree {
        Some(crate::open_session::session_branch_name()?)
    } else {
        value("branch").map(str::to_owned)
    };
    let open = crate::open_session::Open {
        worker,
        project,
        general,
        agent,
        mode: value("mode"),
        model: value("model"),
        effort: value("effort"),
        view,
        goal,
        parent: value("parent"),
        no_parent: given("no-parent"),
        after: value("after"),
        branch,
        base: value("base"),
        background: given("background"),
        with: call.values.values("with"),
        decided: None,
    };
    if terminal {
        return crate::open_session::terminal(call, config, &open, value("run"));
    }
    match &task {
        Some((file, id, _)) => {
            let sessions = crate::profile::path(call, "sessions")?;
            crate::task_start::start(call, Path::new(file), Path::new(&sessions), id, || {
                crate::open_session::opened(call, config, &open)
            })
        }
        None => crate::open_session::open(call, config, &open),
    }
}

/// `readTextFile(absolute(file), 'goal file')`: the file's text, or core's refusal.
fn goal_file(file: &str) -> Result<String, (&'static str, String)> {
    let cwd = std::env::current_dir().map_err(|_| ("usage", String::new()))?;
    let path = std::path::absolute(cwd.join(file)).map_err(|_| ("usage", String::new()))?;
    let shown = path.to_string_lossy().into_owned();
    if !std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err(("not_found", format!("no goal file at {shown}")));
    }
    let bytes = std::fs::read(&path).map_err(|e| {
        let code = match e.kind() {
            std::io::ErrorKind::PermissionDenied => "EACCES",
            _ => "EIO",
        };
        (
            "usage",
            format!("cannot read the goal file {shown}: {code}"),
        )
    })?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    String::from_utf8(bytes.to_vec())
        .map_err(|_| ("usage", format!("the goal file {shown} is not UTF-8 text")))
}

/// openSession's refusals for a start from an item, which goes on in the original: the session
/// it waits on, the parent named, the project (launchProject), then its agent's binary.
fn from_refusal(
    call: &Call,
    config: &serde_json::Value,
    project: &str,
    agent: Option<&str>,
) -> Option<ExitCode> {
    let waits = [
        ("after", "to wait on; see mesa sessions"),
        (
            "parent",
            "to be the parent; see mesa sessions, or pass --no-parent",
        ),
    ];
    for (flag, what) in waits {
        if let Some(id) = call.values.value(flag) {
            if crate::profile::has_record(call, id)? {
                return None;
            }
            let message = format!("no session {id} {what}");
            return Some(fail(call.json, "not_found", &message));
        }
    }
    if let Err(code) = crate::projects::registered(call, project)? {
        return Some(code);
    }
    // A missing mesa.yaml (written back) or one Rust cannot read is the original's.
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let dir = registry.iter().find(|e| e["name"] == project)?["path"].as_str()?;
    let read = crate::projects::project(dir)?;
    let agent = agent
        .or_else(|| read["agent"].as_str())
        .or_else(|| config["defaultAgent"].as_str())?;
    agent_refusal(call.json, agent)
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
