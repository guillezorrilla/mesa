//! `mesa swap` (sessions/start/swap.ts `swapAgent`, the service's `swap`, the CLI's
//! commands/swap.ts): a fresh session's agent swapped in place, the same record and folder with
//! the new agent in a new window, the old window closed once it runs; the record put back when the
//! launch fails. A session across several projects goes to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agent_command as agents;
use crate::dispatch::Call;
use crate::launch::Ctx;
use crate::output::{fail, usage_error};

pub fn answer(call: &Call, config: Value) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    let to = call.one("agent")?;
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let ctx = Ctx::new(call, config)?;
    let found = crate::open_session::find(&ctx, id)??;
    let text = |k: &str| found.get(k).and_then(Value::as_str);
    let refuse = |why: String| Some(usage_error(json, &format!("session {id} {why}")));
    let kind = text("kind")?;
    let old = text("agent")?;
    if kind != "interactive" || old == "terminal" {
        let what = if old == "terminal" { "terminal" } else { kind };
        return refuse(format!("is a {what}; only an agent session swaps"));
    }
    let state = found["lastState"]["state"].as_str()?;
    if crate::open_session::is_over(&found) || state == "queued" {
        return refuse(format!(
            "is not running; mesa open a new one with --agent {to}"
        ));
    }
    if found.get("background").is_some_and(|b| b == true) {
        return refuse("runs in Claude's background mode, which only Claude has".into());
    }
    // launchAgent: a known agent that answers.
    if agents::binary(to).is_none() {
        let message = format!("unknown agent {to}; agents are claude, codex, antigravity");
        return Some(fail(json, "agent_unavailable", &message));
    }
    if let Some(why) = crate::open_session::probe(to) {
        return Some(fail(json, "agent_unavailable", &why));
    }
    if to == old {
        return refuse(format!("already runs {to}"));
    }
    if state == "working" {
        return refuse("is working; swap it once it is idle".into());
    }
    let events_dir = Path::new(&ctx.sessions).join("events");
    let hooked = crate::hook_events::read(&events_dir, id)?;
    let sent = found["events"]
        .as_array()?
        .iter()
        .any(|e| e["type"] == "send");
    let goal = text("goal").is_some_and(|g| !crate::schema::js_trim(g).is_empty());
    if goal || sent || hooked.iter().any(|e| e["event"] == "UserPromptSubmit") {
        return refuse(format!(
            "has a conversation, which {to} cannot carry on: mesa handoff {id} --agent {to} --note <file>"
        ));
    }
    let project = text("project")?.to_owned();
    let dir = match crate::launch::project_dir(call, &project)? {
        Ok(dir) => dir,
        Err((code, message)) => return Some(fail(json, code, &message)),
    };
    // Its other projects' folders as the new agent's: the original's.
    if found.get("additional").is_some() {
        return None;
    }
    let skills = match &dir {
        Some(_) => Some(crate::skills::linker(call, &project)?),
        None => None,
    };
    let codex_untrusted = crate::open_session::codex_untrusted(&ctx, to)?;
    let agent_session_id = if to == "claude" {
        Some(crate::state::uuid()?)
    } else {
        None
    };
    let before: Vec<(&str, Option<Value>)> =
        ["agent", "agentSessionId", "mode", "tmux", "lastState"]
            .into_iter()
            .map(|k| (k, found.get(k).cloned()))
            .collect();
    let now = crate::state::now_iso();
    let sessions = Path::new(&ctx.sessions);
    let swapped = crate::records::update(sessions, id, |r| {
        r.insert("agent".into(), json!(to));
        match &agent_session_id {
            Some(uuid) => r.insert("agentSessionId".into(), json!(uuid)),
            None => r.shift_remove("agentSessionId"),
        };
        r.shift_remove("mode");
        let mut tmux = r["tmux"].clone();
        tmux["window"] = json!(format!("{to}-{id}"));
        r.insert("tmux".into(), tmux);
        r.insert(
            "lastState".into(),
            json!({"state": "idle", "confidence": 0.6, "at": now, "source": "mesa"}),
        );
        true
    })?;
    // The old agent's hooks spoke for it, not for the new one.
    let _ = std::fs::remove_file(events_dir.join(format!("{id}.jsonl")));
    let launch = agents::Launch {
        defaults: &ctx.config["agents"],
        model: None,
        effort: None,
    };
    let command = |r: &Map<String, Value>| {
        let start = agents::Start {
            id: r.get("id")?.as_str()?,
            logs: &ctx.logs,
            agent_session_id: agent_session_id.as_deref(),
            goal: None,
            mode: None,
            disallowed: &[],
            dirs: &[],
        };
        agents::start_command(to, &launch, &start)
    };
    let start = crate::launch::Start {
        additional: Vec::new(),
        worktree: None,
        project: dir.as_deref(),
        skills,
        codex_untrusted,
        command: &command,
    };
    let (record, warning) = match crate::launch::start(&ctx, swapped, &start) {
        Ok(done) => done,
        Err((code, message)) => {
            crate::records::update(sessions, id, |r| {
                for (k, v) in &before {
                    match v {
                        Some(v) => r.insert((*k).into(), v.clone()),
                        None => r.shift_remove(*k),
                    };
                }
                true
            });
            return Some(fail(json, code, &message));
        }
    };
    let target = format!(
        "={}:={}",
        found["tmux"]["session"].as_str()?,
        found["tmux"]["window"].as_str()?
    );
    let _ = crate::tmux::call(&ctx.socket, &["kill-window", "-t", &target]);
    let inputs = |_: Option<&str>| {
        let mut inputs = Map::new();
        inputs.insert("id".into(), json!(id));
        inputs.insert("agent".into(), json!(to));
        inputs
    };
    let mut outputs = Map::new();
    outputs.insert("window".into(), record["tmux"]["window"].clone());
    if let Some(a) = record.get("agentSessionId") {
        outputs.insert("agentSessionId".into(), a.clone());
    }
    let summary = format!("Swapped session {id} to {to}");
    let (receipt, unkept) = crate::open_session::guardrail_receipt(
        &ctx,
        &record,
        None,
        record["agent"].as_str(),
        None,
        &inputs,
        outputs,
        summary,
    )?;
    let warning = crate::launch::join_warnings(warning, unkept);
    let mut data = record;
    data.insert("receipt".into(), receipt);
    let said = format!("swapped {id} to {to}");
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("{said}\nwarning: {w}")
        }
        None => said,
    };
    Some(crate::output::say_data(json, &Value::Object(data), &text))
}
