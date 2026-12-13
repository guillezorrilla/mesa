//! `mesa handoff --keep` (sessions/start/handoff.ts `handoffSession`, the service's `handoff`, the
//! CLI's commands/handoff.ts): a session's work continued in a successor that starts from its goal
//! and a copy of the note, the session left running. A handoff that stops the session (core's
//! stop), a background session, and one across several projects go to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agent_command as agents;
use crate::dispatch::Call;
use crate::launch::{Ctx, GENERAL};
use crate::output::{fail, usage_error};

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
    let id = call.one("session")?;
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let keep = call.values.given("keep");
    // stopHandedOff: the session's stop is core's.
    if !keep {
        return None;
    }
    let requested = call.values.value("agent");
    // absolute(): the note from the working folder.
    let given = call.values.value("note")?;
    let note = if given.starts_with('/') {
        crate::project_folder::normalize(given)
    } else {
        let cwd = std::env::current_dir().ok()?;
        crate::project_folder::normalize(&format!("{}/{given}", cwd.to_str()?))
    };
    let ctx = Ctx::new(call, config)?;
    let from = crate::open_session::find(&ctx, id)??;
    let text = |k: &str| from.get(k).and_then(Value::as_str);
    let refuse = |message: String| Some(usage_error(json, &message));
    let project = text("project")?.to_owned();
    if project == GENERAL {
        return refuse(format!(
            "session {id} is General; handoff requires a project"
        ));
    }
    let own = text("agent")?.to_owned();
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
    let agent = requested.unwrap_or(&own).to_owned();
    let mode = if requested.is_none() {
        text("mode")
    } else {
        None
    };
    if requested.is_none() && from.get("background").is_some_and(|b| b == true) {
        return None;
    }
    if text("kind") == Some("run") {
        return refuse(format!(
            "session {id} is a skill run (mesa run), which has no work to hand off: its agent reads no input and ends by itself"
        ));
    }
    let state = from["lastState"]["state"].as_str()?;
    if !AGENT_STATES.contains(&state) {
        return refuse(format!(
            "session {id} never ran ({state}): no work to hand off"
        ));
    }
    let Some(goal) = text("goal").filter(|g| !g.is_empty()).map(str::to_owned) else {
        return refuse(format!(
            "session {id} has no goal for a successor to start from; open one with mesa open --goal"
        ));
    };
    if !Path::new(&note).exists() {
        return Some(fail(
            json,
            "not_found",
            &format!("no handoff note at {note}"),
        ));
    }
    if from.get("worktree").is_some() {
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
    // requireOwnWorktree over other projects' worktrees, and their folders: the original's.
    if from.get("additional").is_some() {
        return None;
    }
    let dir = match crate::open_session::project(call, &project)? {
        Ok((dir, _)) => dir,
        Err(code) => return Some(code),
    };
    if let Some(why) = crate::open_session::probe(&agent) {
        return Some(fail(json, "agent_unavailable", &why));
    }
    let agent_session_id = if agent == "claude" {
        Some(crate::state::uuid()?)
    } else {
        None
    };
    let handoffs = crate::profile::path(call, "handoffs")?;
    let launch = agents::Launch {
        defaults: &ctx.config["agents"],
        model: None,
        effort: None,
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
    let placeholder = handoff_goal(&goal, &format!("{handoffs}/xxxxxxxx.md"));
    if let Some(message) = agents::goal_command_refusal(Some(&placeholder), &agent) {
        return refuse(message);
    }
    let line = crate::launch::window_command(
        &agent,
        "interactive",
        &command("xxxxxxxx", &placeholder)?,
        &crate::launch::goal_preparing(&ctx, "interactive", Some(&placeholder)),
    );
    if let Some(message) = crate::launch::command_refusal(&line) {
        return refuse(message);
    }
    let at = crate::state::now_iso();
    let mut fields = Map::new();
    fields.insert("project".into(), json!(project));
    fields.insert("agent".into(), json!(agent));
    if let Some(m) = mode {
        fields.insert("mode".into(), json!(m));
    }
    if let Some(a) = &agent_session_id {
        fields.insert("agentSessionId".into(), json!(a));
    }
    fields.insert("parent".into(), json!(id));
    if let Some(cwd) = text("cwd") {
        fields.insert("cwd".into(), json!(cwd));
    }
    let copied = std::cell::RefCell::new(None::<String>);
    let sessions = ctx.sessions.clone();
    let prepare = |created: Map<String, Value>| {
        let sid = created.get("id")?.as_str()?.to_owned();
        let path = format!("{handoffs}/{sid}.md");
        std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
            .create(&handoffs)
            .ok()?;
        std::fs::copy(&note, &path).ok()?;
        *copied.borrow_mut() = Some(path.clone());
        let goal = handoff_goal(&goal, &path);
        crate::records::update(Path::new(&sessions), &sid, |r| {
            r.insert("goal".into(), json!(goal));
            r.insert("handoffFrom".into(), json!(id));
            r.insert(
                "events".into(),
                json!([{"type": "handoff", "at": at, "from": id, "note": path}]),
            );
            true
        })
    };
    let start_command =
        |r: &Map<String, Value>| command(r.get("id")?.as_str()?, r.get("goal")?.as_str()?);
    let start = crate::launch::Start {
        additional: Vec::new(),
        worktree: None,
        project: Some(&dir),
        skills: Some(crate::skills::linker(call, &project)?),
        codex_untrusted: crate::open_session::codex_untrusted(&ctx, &agent)?,
        command: &start_command,
    };
    let started = crate::launch::launch_prepared(&ctx, fields, &start, &prepare)?;
    let path = copied.borrow().clone();
    let (to, warning) = match started {
        Ok(done) => done,
        Err((code, message)) => {
            if let Some(path) = path {
                let _ = std::fs::remove_file(path);
            }
            return Some(fail(json, code, &message));
        }
    };
    let path = path?;
    let to_id = to["id"].as_str()?.to_owned();
    // The successor runs now, so marking the session is best effort.
    let marked = crate::records::update(Path::new(&ctx.sessions), id, |r| {
        if let Some(Value::Array(events)) = r.get_mut("events") {
            events.push(json!({"type": "handoff", "at": at, "to": to_id, "note": path}));
        }
        true
    });
    let warning = match marked {
        Some(_) => warning,
        None => return None,
    };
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
    outputs.insert("stop".into(), json!("kept"));
    let summary = format!("Handed off session {id} to {to_id} (kept)");
    let (receipt, unkept) = crate::open_session::guardrail_receipt(
        &ctx,
        &to,
        Some(id),
        to["agent"].as_str(),
        None,
        &inputs,
        outputs,
        summary,
    )?;
    let warning = crate::launch::join_warnings(warning, unkept);
    let mut data = Map::new();
    data.insert("from".into(), json!(id));
    data.insert("to".into(), json!(to_id));
    data.insert("note".into(), json!(path));
    data.insert("receipt".into(), receipt);
    let said = format!("handed off {id} to {to_id}, note at {path}; {id} keeps running");
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("{said}\nwarning: {w}")
        }
        None => said,
    };
    Some(crate::output::say_data(json, &Value::Object(data), &text))
}

/// `handoffGoal`: the session's goal, its earlier handoff line and worker brief dropped, then the
/// note's line.
fn handoff_goal(goal: &str, note: &str) -> String {
    // NOTE_LINE: /\n\nRead the handoff note at .+ first\.$/, `.` never a line end.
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
    format!(
        "{}\n\nRead the handoff note at {note} first.",
        crate::open_session::without_brief(own)
    )
}
