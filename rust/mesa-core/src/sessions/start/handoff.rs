//! `mesa handoff` (sessions/start/handoff.ts `handoffSession` and `stopHandedOff`, the service's
//! `handoff`, the CLI's commands/handoff.ts): a session's work continued in a successor that starts
//! from its goal and a copy of the note, taking over its worktree, then the session stopped (sessions/end/stop.rs),
//! from the tmux server a moment later when it hands itself off, or left running with --keep. A
//! background session, one across several projects, and a stop that is the original's (a queued
//! session after it) go to the original before anything is written.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::command as agents;
use crate::bots::home::brief::Kind;
use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};
use crate::sessions::start::launch::{Ctx, GENERAL};

/// AGENT_STATES: the states Faro places a session in.
const AGENT_STATES: [&str; 6] = [
    "working",
    "waiting-permission",
    "waiting-question",
    "idle",
    "done",
    "failed",
];

pub fn answer(call: &Call, config: Value) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let keep = call.values.given("keep");
    let requested = call.values.value("agent");
    // absolute(): the note from the working folder.
    // --note is required: the prelude has refused a call without it.
    let given = call.values.value("note").unwrap_or_default();
    let note = if given.starts_with('/') {
        crate::projects::folder::normalize(given)
    } else {
        let cwd = std::env::current_dir().unwrap_or_default();
        crate::projects::folder::normalize(&format!("{}/{given}", cwd.to_string_lossy()))
    };
    let ctx = Ctx::new(call, config)?;
    let Some(from) = crate::sessions::start::open::find(&ctx, id)? else {
        return Some(fail(json, "not_found", &format!("no session {id}")));
    };
    let text = |k: &str| from.get(k).and_then(Value::as_str);
    let refuse = |message: String| Some(usage_error(json, &message));
    // The record schema requires a project, an agent and a state.
    let project = text("project").unwrap_or_default().to_owned();
    if project == GENERAL {
        return refuse(format!(
            "session {id} is General; handoff requires a project"
        ));
    }
    let own = text("agent").unwrap_or_default().to_owned();
    if own == "terminal" {
        return refuse(format!(
            "session {id} is a plain terminal; it has no agent work to hand off"
        ));
    }
    if let Some(asked) = requested
        && agents::binary(asked).is_none()
    {
        return refuse(format!(
            "unknown handoff agent {asked}; use claude, codex, or antigravity"
        ));
    }
    // A bot's Home or Slack thread: its successor is the bot's next one, started as the bot is now.
    let bot = text("bot").and_then(|name| crate::bots::store::get(call, name).ok());
    if let (true, Some(bot)) = (keep, &bot) {
        let name = bot["name"].as_str().unwrap_or_default();
        return refuse(format!(
            "{name} has one {}, so it cannot be kept beside its successor",
            match Kind::of(|key| from.contains_key(key)) {
                _ if from.contains_key("automation") => "active check for each monitor",
                Kind::Thread => "session for each Slack thread",
                Kind::Chat { .. } | Kind::Work { .. } => "session for each separate chat",
                Kind::Home => "Home",
            }
        ));
    }
    if keep
        && let Err(failure) = crate::bots::crew::workers::uses(call)
            .and_then(|()| crate::bots::crew::workers::place(call, &from))
    {
        return Some(failure.answer(json));
    }
    let its = |key: &str| bot.as_ref().and_then(|b| b[key].as_str());
    let agent = requested.or(its("agent")).unwrap_or(&own).to_owned();
    // The session's mode goes over only with its own agent.
    let mode = text("mode").filter(|_| agent == own && requested.is_none());
    if requested.is_none() && from.get("background").is_some_and(|b| b == true) {
        return None;
    }
    if text("kind") == Some("run") {
        return refuse(format!(
            "session {id} is a skill run (mesa run), which has no work to hand off: its agent reads no input and ends by itself"
        ));
    }
    let state = from["lastState"]["state"].as_str().unwrap_or_default();
    if !AGENT_STATES.contains(&state) {
        return refuse(format!(
            "session {id} never ran ({state}): no work to hand off"
        ));
    }
    let goal = text("goal").filter(|g| !g.is_empty()).map(str::to_owned);
    // One continued from a share has no goal: its successor starts from what it was told.
    let Some(goal) = goal.or_else(|| crate::sessions::share::opening::files::told(call, &from))
    else {
        return refuse(format!(
            "session {id} has no goal for a successor to start from; open one with mesa open --goal"
        ));
    };
    let goal = match &bot {
        Some(bot) if from.contains_key("automation") => {
            match crate::bots::home::brief::check(&ctx.config, bot) {
                Ok(brief) => {
                    format!(
                        "{brief}\n\nContinue the monitor check using the handoff note.\n\n{}",
                        crate::bots::checks::TOLD
                    )
                }
                Err(failure) => return Some(failure.answer(json)),
            }
        }
        Some(bot) => {
            let kind = Kind::of(|key| from.contains_key(key)).successor();
            match crate::bots::home::brief::goal(call, &ctx.config, bot, kind) {
                Ok(brief) => brief,
                Err(failure) => return Some(failure.answer(json)),
            }
        }
        None => goal,
    };
    if !Path::new(&note).exists() {
        return Some(fail(
            json,
            "not_found",
            &format!("no handoff note at {note}"),
        ));
    }
    if keep && from.get("worktree").is_some() {
        let others = from
            .get("additional")
            .and_then(Value::as_array)
            .map(|list| {
                let names: Vec<&str> = list.iter().filter_map(|a| a["project"].as_str()).collect();
                format!(", and in {}'s,", names.join(", "))
            })
            .unwrap_or_default();
        return refuse(format!(
            "session {id} runs in its own worktree{others} which its successor takes over; two sessions never share one, so it cannot be kept"
        ));
    }
    // Other projects' worktrees, whose skills the successor links again: the original's.
    if from.get("additional").is_some() {
        return None;
    }
    // requireOwnWorktree: one a newer session holds now is not this one's to hand over.
    let records: Vec<Value> = crate::sessions::record::store::readable(Path::new(&ctx.sessions))?
        .into_iter()
        .map(Value::Object)
        .collect();
    let holders = crate::sessions::record::holders::worktree_holders(&records);
    if let Some(taken) =
        crate::sessions::record::holders::taken_over(&Value::Object(from.clone()), &holders).first()
    {
        return refuse(format!(
            "the worktree at {} is session {}'s now: two sessions never share one",
            taken["worktree"].as_str().unwrap_or_default(),
            taken["holder"].as_str().unwrap_or_default()
        ));
    }
    // stopHandedOff's way, settled before the successor starts: later from the server when it
    // hands itself off, else now, which must be a stop sessions/end/stop.rs makes.
    let (caller, _) = crate::sessions::start::open::caller(&ctx)?;
    let itself = caller.as_ref().and_then(|c| c.get("id")) == Some(&json!(id));
    let dir = match crate::sessions::start::open::project(call, &project)? {
        Ok((dir, _)) => dir,
        Err(code) => return Some(code),
    };
    if let Some(why) = crate::sessions::start::open::probe(&ctx, &agent) {
        return Some(why.answer(json));
    }
    // INFALLIBLE: a UUID only needs /dev/urandom.
    let agent_session_id =
        (agent == "claude").then(|| crate::shared::state::uuid().expect("a UUID"));
    let handoffs = crate::profile::context::path_of(call, "handoffs");
    // A bot's model is one of its own agent's.
    let of_bot = |key: &str| its(key).filter(|_| its("agent") == Some(agent.as_str()));
    let carried = crate::bots::crew::workers::carried(call, &from);
    let permission = carried
        .get("permissionMode")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if let Some(why) = crate::agents::permission_modes::refusal(&agent, permission.as_deref()) {
        return Some(fail(json, "agent_unavailable", &why));
    }
    let reads = crate::bots::home::reads::of(&from);
    let mut as_was = carried.clone();
    as_was.insert("agent".into(), json!(agent));
    // Unless its bot was given another mode since.
    let agent_mode = crate::sessions::host::mode_kept::mode_kept(call, &from).filter(|_| {
        agent != "codex" && agent == own && permission.as_deref() == text("permissionMode")
    });
    if let Some(m) = &agent_mode {
        as_was.insert("agentMode".into(), json!(m));
    }
    let launch = agents::Launch {
        defaults: &crate::agents::permission_modes::record_defaults(&ctx.config["agents"], &as_was),
        model: of_bot("model"),
        effort: of_bot("effort"),
        reads: reads.as_deref(),
    };
    let command = |sid: &str, goal: &str| {
        let start = agents::Start {
            id: sid,
            logs: &ctx.logs,
            agent_session_id: agent_session_id.as_deref(),
            goal: Some(goal),
            mode,
            disallowed: &[],
            dirs: &[],
        };
        agents::start_command(&agent, &launch, &start)
    };
    // Checked before anything is written, with a note path as long as the successor's will be.
    let active = match text("task")
        .map(|task| crate::tasks::start::active(call, task))
        .transpose()
    {
        Ok(found) => found.flatten().filter(|t| t["worker"] == id),
        Err(failure) => return Some(failure.answer(json)),
    };
    let task = active.as_ref().and_then(|t| t["id"].as_str());
    // A follow-up has its own spec, even on resume. Retries keep their saved reuse paragraph.
    let goal = active
        .as_ref()
        .filter(|t| !t["attempts"].is_array())
        .map(crate::tasks::criteria::goal)
        .unwrap_or(goal);
    let brief = task
        .filter(|_| from.get("brief").is_some())
        .and_then(|_| crate::sessions::board::successors::parent_now(&records, id))
        .map(|parent| crate::sessions::start::open::worker_brief(&parent));
    let prepare_goal = |path: &str| {
        let next = handoff_goal(&goal, path);
        match &brief {
            Some(words) => format!("{next}\n\n{words}"),
            None => next,
        }
    };
    let placeholder = prepare_goal(&format!("{handoffs}/xxxxxxxx.md"));
    if let Some(message) = agents::goal_command_refusal(Some(&placeholder), &agent) {
        return refuse(message);
    }
    let line = crate::sessions::start::launch::window_command(
        &agent,
        "interactive",
        &command("xxxxxxxx", &placeholder)?,
        &crate::sessions::start::launch::goal_preparing(&ctx, "interactive", Some(&placeholder)),
    );
    if let Some(message) = crate::sessions::start::launch::command_refusal(&line) {
        return refuse(message);
    }
    let at = crate::shared::state::now_iso();
    let mut fields = Map::new();
    fields.insert("project".into(), json!(project));
    fields.insert("agent".into(), json!(agent));
    if let Some(m) = mode {
        fields.insert("mode".into(), json!(m));
    }
    if let Some(m) = agent_mode {
        fields.insert("agentMode".into(), json!(m));
    }
    if let Some(a) = &agent_session_id {
        fields.insert("agentSessionId".into(), json!(a));
    }
    for key in ["model", "effort"] {
        if let Some(v) = of_bot(key) {
            fields.insert(key.into(), json!(v));
        }
    }
    if let Some(name) = text("bot") {
        fields.insert("bot".into(), json!(name));
        if let Some(run) = from.get("automation") {
            fields.insert("automation".into(), run.clone());
            fields.extend(from.get("name").map(|name| ("name".into(), name.clone())));
        }
    }
    for key in ["slack", "botChat"] {
        let Some(kept) = from.get(key) else { continue };
        fields.insert(key.into(), kept.clone());
        // A thread is named for who asks, as nothing else may name it: that would be from Slack's
        // words. A separate chat keeps its title.
        fields.extend(from.get("name").map(|name| ("name".into(), name.clone())));
    }
    // What its bot was given in it.
    for key in ["from", "pull", "botGroup", "botPass"] {
        if let Some(given) = from.get(key).filter(|_| from.contains_key("botChat")) {
            fields.insert(key.into(), given.clone());
        }
    }
    if let Some(reads) = from.get("reads") {
        fields.insert("reads".into(), reads.clone());
    }
    if let Some(task) = task {
        fields.insert("task".into(), json!(task));
    }
    if brief.is_some() {
        fields.insert("brief".into(), json!(true));
    }
    if from.contains_key("pinContext") {
        fields.insert("pinContext".into(), json!("private"));
    }
    fields.extend(carried);
    if let Some(view) = crate::agents::command::needed_view(&fields) {
        fields.insert("view".into(), json!(view));
    }
    fields.insert("parent".into(), json!(id));
    if let Some(w) = from.get("worktree") {
        fields.insert("worktree".into(), w.clone());
    }
    if let Some(cwd) = text("cwd") {
        fields.insert("cwd".into(), json!(cwd));
    }
    let copied = std::cell::RefCell::new(None::<String>);
    let sessions = ctx.sessions.clone();
    let prepared = std::cell::Cell::new(false);
    let prepare = |created: Map<String, Value>| {
        let sid = created.get("id")?.as_str()?.to_owned();
        let path = format!("{handoffs}/{sid}.md");
        std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
            .create(&handoffs)
            .ok()?;
        std::fs::copy(&note, &path).ok()?;
        *copied.borrow_mut() = Some(path.clone());
        let goal = prepare_goal(&path);
        crate::sessions::record::store::edit(Path::new(&sessions), &sid, |r| {
            r.insert("goal".into(), json!(goal));
            r.insert("handoffFrom".into(), json!(id));
            r.insert(
                "events".into(),
                json!([{"type": "handoff", "at": at, "from": id, "note": path}]),
            );
            true
        })
        .inspect(|_| prepared.set(true))
    };
    let start_command = |r: &Map<String, Value>| {
        let text = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default();
        command(text("id"), text("goal"))
    };
    let start = crate::sessions::start::launch::Start {
        carried: Vec::new(),
        additional: Vec::new(),
        worktree: None,
        project: Some(&dir),
        skills: Some(crate::skills::service::linker(call, &project)?),
        codex_untrusted: crate::sessions::start::open::codex_untrusted(&ctx, &agent)?,
        command: &start_command,
        in_place: false,
    };
    use crate::sessions::input::queue;
    let claimed =
        if let Some(t) = task.filter(|_| active.as_ref().is_some_and(|a| a["state"] == "queued")) {
            match queue::claim_follow(call, id, t) {
                Ok(message) => Some(message),
                Err(why) => return refuse(why),
            }
        } else {
            None
        };
    let started = crate::sessions::start::launch::launch_prepared(&ctx, fields, &start, &prepare);
    let path = copied.borrow().clone();
    if let Some(message) = claimed.as_deref()
        && (!prepared.get()
            || matches!(
                started,
                Some(Err(("usage" | "not_found" | "invalid_config", _)))
            ))
    {
        if let Err(why) = queue::release_follow(call, message) {
            return Some(fail(json, "internal", &why));
        }
        if text("agent") == Some("claude") {
            crate::hooks::rewake::notify(Path::new(&sessions), id);
        }
    }
    let (to, warning) = match started? {
        Ok(done) => done,
        Err((code, message)) => {
            if let Some(path) = path {
                let _ = std::fs::remove_file(path);
            }
            return Some(fail(json, code, &message));
        }
    };
    // A started successor has had its note copied (`prepare`).
    let path = path.unwrap_or_default();
    let to_id = to["id"].as_str().unwrap_or_default().to_owned();
    if let Some(task) = task
        && let Err(why) = crate::tasks::start::handoff(call, task, id, &to_id)
    {
        // Keep the original worker and its checkout if the attempt could not move.
        let (_, stopped) = stop_handed_off(call, &ctx, &to_id, false, false);
        let recovery = match stopped {
            Some(message) => message,
            None => {
                let detached = crate::sessions::record::store::update(
                    Path::new(&ctx.sessions),
                    &to_id,
                    |_| {
                        vec![
                            ("task", None),
                            ("worktree", None),
                            ("handoffFrom", None),
                            ("parent", None),
                            ("brief", None),
                        ]
                    },
                );
                if matches!(detached, Some(Ok(_))) {
                    format!("stopped successor {to_id}")
                } else {
                    format!("successor {to_id} stopped but still holds its worktree")
                }
            }
        };
        return Some(fail(
            json,
            "internal",
            &format!("{}; kept {id}, {recovery}", why.message),
        ));
    }
    if let Some(message) = claimed {
        let _ = queue::remove(&queue::terminal(call), &message);
    }
    // The successor runs now, so marking the session is best effort: a failure is a warning.
    let marked = crate::sessions::record::store::edit(Path::new(&ctx.sessions), id, |r| {
        if let Some(Value::Array(events)) = r.get_mut("events") {
            events.push(json!({"type": "handoff", "at": at, "to": to_id, "note": path}));
        }
        true
    });
    let warning = match marked {
        Some(_) => warning,
        None => {
            let why = crate::sessions::record::store::record(Path::new(&ctx.sessions), id)
                .err()
                .map_or_else(
                    || "the record could not be written".to_owned(),
                    |f| f.message,
                );
            let why = format!("session {id} not marked handed off: {why}");
            crate::sessions::start::launch::join_warnings(warning, Some(why))
        }
    };
    let (stop, stopped) = stop_handed_off(call, &ctx, id, keep, itself);
    let warning = crate::sessions::start::launch::join_warnings(warning, stopped);
    let inputs = |_: Option<&str>| {
        let mut inputs = Map::new();
        inputs.insert("id".into(), json!(id));
        inputs.insert("note".into(), json!(note));
        inputs.insert("keep".into(), json!(keep));
        if let Some(a) = requested.filter(|a| !a.is_empty()) {
            inputs.insert("agent".into(), json!(a));
        }
        inputs
    };
    let mut outputs = Map::new();
    outputs.insert("from".into(), json!(id));
    outputs.insert("to".into(), json!(to_id));
    outputs.insert("note".into(), json!(path));
    outputs.insert("stop".into(), json!(stop));
    let summary = format!("Handed off session {id} to {to_id} ({stop})");
    let (receipt, unkept) = crate::sessions::start::receipt::guardrail_receipt(
        &ctx,
        &to,
        Some(id),
        to["agent"].as_str(),
        None,
        &inputs,
        outputs,
        summary,
    )?;
    let warning = crate::sessions::start::launch::join_warnings(warning, unkept);
    let mut data = Map::new();
    data.insert("from".into(), json!(id));
    data.insert("to".into(), json!(to_id));
    data.insert("note".into(), json!(path));
    data.insert("receipt".into(), receipt);
    let how = match stop.as_str() {
        "kept" => format!("{id} keeps running"),
        "later" => format!("{id} stops in a moment"),
        _ => format!("{id} stopped ({stop})"),
    };
    let said = format!("handed off {id} to {to_id}, note at {path}; {how}");
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("{said}\nwarning: {w}")
        }
        None => said,
    };
    Some(crate::cli::output::say_data(
        json,
        &Value::Object(data),
        &text,
    ))
}

/// `stopHandedOff`: kept; asked of the tmux server to stop it SELF_STOP_DELAY_S later when it hands
/// itself off; else stopped now (lifecycle stop). A stop that fails is a warning, never a failed
/// handoff. Its outcome, and the warning.
fn stop_handed_off(
    call: &Call,
    ctx: &Ctx,
    id: &str,
    keep: bool,
    itself: bool,
) -> (String, Option<String>) {
    let failed = |why: String| {
        let warning = format!("session {id} not stopped: {why}; mesa stop {id}");
        ("failed".to_owned(), Some(warning))
    };
    if keep {
        return ("kept".into(), None);
    }
    if itself {
        let mesa =
            crate::sessions::window::tmux::mesa_command(&ctx.me, &ctx.profile, &["stop", id]);
        let command = format!("sleep 2; {mesa} >/dev/null 2>&1 || :");
        return match crate::sessions::window::tmux::run(
            &ctx.socket,
            &["run-shell", "-b", &command],
            None,
        ) {
            Ok(ran) if ran.ok => ("later".into(), None),
            Ok(ran) => failed(format!(
                "could not run mesa later: {}",
                ran.detail().unwrap_or_default()
            )),
            Err(f) => failed(f.message),
        };
    }
    let dir = Path::new(&ctx.sessions);
    // The lifecycle stop of a session over already changes nothing.
    match crate::sessions::record::store::get(dir, id) {
        Some(r)
            if crate::shared::formats::js_json::truthy(
                r.get("endedAt").unwrap_or(&Value::Null),
            ) =>
        {
            ("already-ended".into(), None)
        }
        Some(r) => {
            match crate::sessions::end::stop::stop_session(call, dir, &Value::Object(r), false) {
                Ok((_, outcome, warning)) => (outcome.into(), warning),
                Err(f) => failed(f.message),
            }
        }
        None => failed(format!("no session {id}")),
    }
}

/// `handoffGoal`: the session's goal, its earlier handoff line and worker brief dropped, then the
/// note's line.
fn handoff_goal(goal: &str, note: &str) -> String {
    // NOTE_LINE: /\n\nRead the handoff note at .+ first\.$/, `.` never a line end.
    let goal = crate::sessions::start::open::without_brief(goal);
    let mut own = goal;
    if let Some(at) = goal.rfind("\n\nRead the handoff note at ") {
        let rest = &goal[at + "\n\nRead the handoff note at ".len()..];
        if rest.len() > " first.".len()
            && rest.ends_with(" first.")
            && !rest.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
        {
            own = &goal[..at];
        }
    }
    format!("{own}\n\nRead the handoff note at {note} first.")
}
