//! The refusals `mesa open` and `mesa worker` give before a session starts, in core's order
//! (sessions/service/lifecycle.ts `open`, then sessions/start/open.ts `openSession`): flags that do
//! not go together (validateOpenInput), the goal (readGoal), the profile, a terminal's project, the
//! session it waits on, the parent named, a worker's parent, the project, and its agent's binary.
//! Outside a Mesa window; a goal file, a checkout, a parent or queue that is there, and every start
//! go to the original.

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
        if from {
            return None;
        }
    }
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
    // openSession: a terminal's project first (launchProject), then its parent.
    if terminal {
        if let Some(p) = project {
            if let Err(code) = crate::projects::registered(call, p)? {
                return Some(code);
            }
            project_file(call, p)?;
        }
        if let Some(parent) = value("parent") {
            if crate::profile::has_record(call, parent)? {
                return None;
            }
            let message = format!(
                "no session {parent} to be the parent; see mesa sessions, or pass --no-parent"
            );
            return Some(fail(json, "not_found", &message));
        }
        // A terminal's command and window are the original's.
        return None;
    }
    // Extra projects and a native background start are the original's.
    if extra || given("background") {
        return None;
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
    };
    crate::open_session::open(call, config, &open)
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
