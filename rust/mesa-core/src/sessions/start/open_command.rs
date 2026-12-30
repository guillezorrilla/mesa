//! `mesa open` and `mesa worker` (sessions/service/lifecycle.ts `open`, then sessions/start/open.ts
//! `openSession`): the refusals in core's order (validateOpenInput, readGoal, the profile), then
//! the start itself (sessions/start/open.rs), a worker's planned task claimed first (tasks/start.rs). A
//! start from an item (--from) builds its goal from the item (sources/imports/mod.rs) and keeps the item on the
//! record; an item not imported yet is imported first, its Write notes run's failure a warning.

use std::path::Path;
use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};
use crate::sessions::record::store::GENERAL_PROJECT;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let worker = call.name == "worker";
    // A worker's text from --task-file, read before anything else.
    let task_file = match call.values.value("task-file").filter(|_| worker) {
        Some(path) => match crate::tasks::spec_file::read(path) {
            Ok(text) => Some(text),
            Err(message) => return Some(usage_error(json, &message)),
        },
        None => None,
    };
    if worker && let Some(code) = worker_mode(call, task_file.as_deref()) {
        return Some(code);
    }
    if !worker {
        // --attach (requireTty) and --as (ticketStartOf) in the CLI, then itemSessions.open's
        // checks, all before the profile opens; a start from an item is the original's.
        let given = |flag: &str| call.values.given(flag);
        if given("attach") && !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
            let message = "not a terminal: run this in one, or use mesa attach --app";
            return Some(usage_error(json, message));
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
        if let Some(message) = refused.or(share_refusal(call)) {
            return Some(usage_error(json, message));
        }
    }
    // The goal a start from an imported item gets, the item, and a failed notes run's warning.
    let (from_goal, from, notes_warning) = if !worker && call.values.given("from") {
        match crate::sources::imports::open_goal(call)? {
            Ok((goal, item, warning)) => (Some(goal), Some(item), warning),
            Err(code) => return Some(code),
        }
    } else {
        (None, None, None)
    };
    // A planned task: the CLI's check, then tasks.start claims it, which needs it in tasks.json.
    if worker && call.values.given("task") && (call.one("task").is_some() || task_file.is_some()) {
        let message = "pass a task text or --task <id>, not both";
        return Some(usage_error(json, message));
    }
    // tasks.start's claim checks come first: the task's spec is the worker's goal.
    let task = if worker && call.values.given("task") {
        let file = crate::profile::context::path(call, "tasks")?;
        let id = call.values.value("task")?;
        match crate::tasks::start::ready(call, Path::new(&file), id)? {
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
        let Some(task) = task_file.as_deref().or(call.one("task")) else {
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
        given("worktree") || ((extra || given("apply-diff")) && !given("branch"))
    };
    let agent = value("agent");
    let worker_agent = |a: &str| crate::agents::command::supports(a, "worker");
    let view = value("view");
    let model = given("model") || given("effort");
    // validateOpenInput, then readGoal: the first refusal is the one given.
    let refused: Option<String> = if worktree && given("branch") {
        Some("pass --worktree or --branch, not both".into())
    } else if given("checkout") && (worktree || given("branch") || extra || general || set("after"))
    {
        Some("--checkout cannot use --worktree, --branch, --with, --general, or --after".into())
    } else if project.is_some() == general && (general || !given("from-share")) {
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
    } else if given("api-ask") && (terminal || !given("no-parent") || !set("goal") || set("after"))
    {
        Some("--api-ask needs an agent, --no-parent and --goal, without --after".into())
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
    } else if goal.is_some_and(|g| crate::shared::formats::schema::js_trim(g).is_empty()) {
        Some("the goal is empty".into())
    } else if goal.is_some_and(|g| g.starts_with('-')) {
        Some("a goal cannot start with -: claude would read it as a flag".into())
    } else {
        None
    };
    if let Some(message) = refused {
        return Some(usage_error(json, &message));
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
        let refused = if crate::shared::formats::schema::js_trim(g).is_empty() {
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
    // A share's text is fetched before anything of the start is made; its key goes no further.
    let asked = project.or(general.then_some(GENERAL_PROJECT));
    let share = match crate::sessions::share::opening::start::given(call, asked) {
        Ok(share) => share,
        Err(failure) => return Some(failure.answer(json)),
    };
    let goal = match &share {
        Some(share) => goal.map(|own| share.goal(&own)),
        None => goal,
    };
    let own = share.as_ref().map(|share| share.project.clone());
    let general = general || own.as_deref() == Some(GENERAL_PROJECT);
    let project = project.or(own.as_deref()).filter(|_| !general);
    if share.is_some() && general && (worktree || given("branch") || given("checkout")) {
        return Some(usage_error(json, "a General session has no worktree"));
    }
    // The recorded action: openDeps() opens the profile first.
    let config = match crate::profile::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // lifecycle's `named`: a worktree of its own on a branch Mesa names, a ticket's (ticketBranch)
    // when it starts from one with a title.
    let ticket = from.as_ref().and_then(|f| {
        let (source, id, title) = (
            f["source"].as_str()?,
            f["id"].as_str()?,
            f["title"].as_str(),
        );
        title
            .filter(|t| !t.is_empty() && crate::sources::imports::is_ticket(source, id))
            .map(|t| (id, t))
    });
    let branch = if worktree {
        Some(match ticket {
            Some((id, title)) => crate::tickets::start::ticket_branch(id, title)?,
            None => crate::sessions::start::open::session_branch_name()?,
        })
    } else {
        value("branch").map(str::to_owned)
    };
    // checkoutWorktree: the linked worktree it runs in, before openSession's own refusals.
    let worktree = match (value("checkout"), project) {
        (Some(selected), Some(name)) => {
            let selected = crate::sessions::record::opened::absolute(selected)?;
            match crate::worktrees::create::checkout(call, name, &selected)? {
                Ok(worktree) => Some(worktree),
                Err((code, message)) => return Some(fail(json, code, &message)),
            }
        }
        _ => None,
    };
    // --reuse: the task's last worker's worktree and branch, and a goal that says what it left.
    let mut goal = goal;
    let (branch, worktree, reused) = match (&task, call.values.given("reuse")) {
        (Some((file, id, _)), true) => {
            match crate::tasks::reuse::last_worktree(call, Path::new(file), id, project?)? {
                Ok((worktree, paragraph)) => {
                    goal = goal.map(|g| format!("{paragraph}\n\n{g}"));
                    let path = worktree["path"].as_str().map(str::to_owned);
                    (None, Some(worktree), path)
                }
                Err(message) => return Some(usage_error(json, &message)),
            }
        }
        (None, true) => return Some(usage_error(json, "--reuse needs --task <id>")),
        _ => (branch, worktree, None),
    };
    let mut open = crate::sessions::start::open::Open {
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
        from,
        attach: given("attach"),
        checkout: reused.as_deref().or(value("checkout")),
        worktree,
        decided: None,
        cwd: None,
        automation: None,
        review: None,
        bot: None,
        slack: None,
        advisor: value("advisor").map(|name| (name, value("advisor-checks"))),
        share,
    };
    // lifecycle.ts `open` with `guardrail: { yes }`, a person starting it from the phone (its
    // `guardrail` option, which no flag carries): the goal passes the guardrail first.
    let gated;
    if let Some(yes) = value("guardrail") {
        let text = open.goal.clone().unwrap_or_default();
        let target = project.unwrap_or_default();
        let (check, gate) = crate::decisions::guardrail::gate::pass_with(
            call,
            "open",
            target,
            &text,
            project,
            [false, yes == "yes", false],
        )?;
        gated = check;
        match gate {
            crate::decisions::guardrail::gate::Gate::Through(how) => {
                open.decided = Some((&gated.decision, how))
            }
            crate::decisions::guardrail::gate::Gate::Blocked(message) => {
                crate::sessions::start::receipt::blocked_receipt(
                    call,
                    &open,
                    &gated.decision,
                    &message,
                );
                let details = Some(gated.value());
                return Some(crate::cli::output::fail_with(
                    json,
                    "guardrail_blocked",
                    &message,
                    details,
                ));
            }
        }
    }
    if terminal {
        return crate::sessions::start::open::terminal(call, config, &open, value("run"));
    }
    match &task {
        Some((file, id, _)) => {
            crate::tasks::start::start(call, Path::new(file), id, reused.as_deref(), || {
                crate::sessions::start::open::opened(call, config, &open)
            })
        }
        None => crate::sessions::start::open::open(call, config, &open, notes_warning),
    }
}

/// What `--from-share` cannot go with, when the call has it.
fn share_refusal(call: &Call) -> Option<&'static str> {
    let given = |flag: &&str| call.values.given(flag);
    if !given(&"from-share") {
        return ["apply-diff", "yes", "from-host"]
            .iter()
            .any(given)
            .then_some("--apply-diff, --yes and --from-host need --from-share");
    }
    let others = ["from", "terminal", "after", "parent", "with", "background"];
    if others.iter().any(given) {
        return Some(
            "--from-share cannot use --from, --terminal, --after, --parent, --with or --background",
        );
    }
    if given(&"apply-diff") && given(&"general") {
        return Some("--apply-diff needs the project the share is of, not --general");
    }
    (given(&"apply-diff") && given(&"checkout"))
        .then_some("--apply-diff needs a new worktree, so no --checkout")
}

/// `mesa worker`'s modes other than a start: --follow, --ready and --keep-awake, one at a time;
/// `None` for a start.
fn worker_mode(call: &Call, task_file: Option<&str>) -> Option<ExitCode> {
    let json = call.json;
    let given = |flag: &str| call.values.given(flag);
    let modes = ["follow", "ready", "keep-awake"]
        .into_iter()
        .filter(|m| given(m))
        .count();
    if modes > 1 {
        return Some(usage_error(
            json,
            "pass one of --follow, --ready or --keep-awake",
        ));
    }
    if given("interrupt") && !given("follow") {
        return Some(usage_error(json, "--interrupt needs --follow <worker>"));
    }
    if given("follow") {
        // `mesa worker --follow <worker> "<task>"`: the text is the one word given.
        let text = task_file
            .or(call.one("task"))
            .or(call.one("project"))
            .unwrap_or_default();
        return crate::tasks::follow::answer(call, text);
    }
    if given("keep-awake") {
        return crate::sessions::end::worker_sleep::keep_awake(call);
    }
    if given("ready") {
        return crate::tasks::ready::answer(call);
    }
    if given("graph") || given("max") {
        return Some(usage_error(json, "--graph and --max need --ready"));
    }
    if call.one("project").is_none() {
        let message = "say which project: mesa worker <project> \"<task>\"";
        return Some(usage_error(json, message));
    }
    None
}

/// `readTextFile(absolute(file), 'goal file')`: the file's text, or core's refusal.
fn goal_file(file: &str) -> Result<String, (&'static str, String)> {
    let path = crate::sessions::record::opened::absolute(file).ok_or(("usage", String::new()))?;
    crate::shared::text_file::read(&path, "goal file")
}
