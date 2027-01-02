//! `mesa swap` (sessions/start/swap.ts `swapAgent`, the service's `swap`, the CLI's
//! commands/swap.ts): a fresh session's agent swapped in place, the same record and folder with
//! the new agent in a new window, the old window closed once it runs; the record put back when the
//! launch fails. Its additional projects' worktrees come along as the new agent's extra folders.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::command as agents;
use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};
use crate::sessions::start::launch::Ctx;

pub fn answer(call: &Call, config: Value) -> Option<ExitCode> {
    Some(swap(call, config).unwrap_or_else(|code| code))
}

/// An internal failure naming the step a shared start helper could not take.
fn lost(json: bool, id: &str, what: &str) -> ExitCode {
    fail(
        json,
        "internal",
        &format!("could not swap session {id}: {what}"),
    )
}

/// `swapAgent`: the answer, or the error that ends it.
fn swap(call: &Call, config: Value) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let to = call.arg("agent");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Err(code);
    }
    let ctx = Ctx::new(call, config).ok_or_else(|| lost(json, id, "no HOME or own path"))?;
    // store.get: a record that does not read, or none, is core's error.
    let found = match crate::sessions::start::open::find(&ctx, id) {
        Some(Some(found)) => found,
        Some(None) => return Err(fail(json, "not_found", &format!("no session {id}"))),
        None => {
            let message = format!("session {id}'s record does not read");
            return Err(fail(json, "invalid_config", &message));
        }
    };
    let text = |k: &str| found.get(k).and_then(Value::as_str);
    let refuse = |why: String| Ok(usage_error(json, &format!("session {id} {why}")));
    let kind = text("kind").unwrap_or_default();
    let old = text("agent").unwrap_or_default();
    if kind != "interactive" || old == "terminal" {
        let what = if old == "terminal" { "terminal" } else { kind };
        return refuse(format!("is a {what}; only an agent session swaps"));
    }
    let state = found["lastState"]["state"].as_str().unwrap_or_default();
    if crate::sessions::start::open::is_over(&found) || state == "queued" {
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
        return Err(fail(json, "agent_unavailable", &message));
    }
    if let Some(why) = crate::sessions::start::open::probe(&ctx, to) {
        return Err(why.answer(json));
    }
    if let Some(why) = crate::agents::permission_modes::refusal(to, text("permissionMode")) {
        return Err(fail(json, "agent_unavailable", &why));
    }
    let needs_chat =
        crate::agents::command::needs_chat(to, text("permissionMode"), found.get("appsOff"));
    if let Some(why) = needs_chat.filter(|_| text("view") != Some("structured")) {
        return Err(fail(json, "agent_unavailable", &why));
    }
    if to == old {
        return refuse(format!("already runs {to}"));
    }
    if state == "working" {
        return refuse("is working; swap it once it is idle".into());
    }
    let events_dir = Path::new(&ctx.sessions).join("events");
    let hooked = crate::hooks::events::read(&events_dir, id)
        .ok_or_else(|| lost(json, id, "its hook events do not read"))?;
    let sent = found
        .get("events")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|e| e["type"] == "send");
    let goal = text("goal").is_some_and(|g| !crate::shared::formats::schema::js_trim(g).is_empty());
    if goal || sent || hooked.iter().any(|e| e["event"] == "UserPromptSubmit") {
        return refuse(format!(
            "has a conversation, which {to} cannot carry on: mesa handoff {id} --agent {to} --note <file>"
        ));
    }
    if crate::sessions::share::opening::files::told(call, &found).is_some()
        && let Some((why, _)) = crate::sessions::show::untold(to, Path::new(&ctx.home), &ctx.me)
    {
        let message = format!("{to} would not be told of the share this session is from. {why}");
        return Err(fail(json, "agent_unavailable", &message));
    }
    let project = text("project").unwrap_or_default().to_owned();
    let dir = crate::sessions::start::launch::project_dir(call, &project)
        .ok_or_else(|| lost(json, id, "its project does not read"))?
        .map_err(|(code, message)| fail(json, code, &message))?;
    let carried = crate::sessions::start::additional::carried(call, &found)
        .ok_or_else(|| lost(json, id, "its additional projects' skills do not read"))?;
    let dirs = crate::sessions::start::additional::dirs(&found);
    let skills = match &dir {
        Some(_) => Some(
            crate::skills::service::linker(call, &project)
                .ok_or_else(|| lost(json, id, "its project's skills do not read"))?,
        ),
        None => None,
    };
    let codex_untrusted = crate::sessions::start::open::codex_untrusted(&ctx, to)
        .ok_or_else(|| lost(json, id, "Codex's hooks do not read"))?;
    let agent_session_id = match to {
        "claude" => {
            Some(crate::shared::state::uuid().ok_or_else(|| lost(json, id, "no random id"))?)
        }
        _ => None,
    };
    let before: Vec<(&str, Option<Value>)> = [
        "agent",
        "agentSessionId",
        "forkOf",
        "forkPoint",
        "forkCut",
        "mode",
        "agentMode",
        "tmux",
        "lastState",
    ]
    .into_iter()
    .map(|k| (k, found.get(k).cloned()))
    .collect();
    let now = crate::shared::state::now_iso();
    let sessions = Path::new(&ctx.sessions);
    let swapped = crate::sessions::record::store::edit(sessions, id, |r| {
        r.insert("agent".into(), json!(to));
        match &agent_session_id {
            Some(uuid) => r.insert("agentSessionId".into(), json!(uuid)),
            None => r.shift_remove("agentSessionId"),
        };
        r.shift_remove("forkOf");
        r.shift_remove("forkPoint");
        r.shift_remove("forkCut");
        r.shift_remove("mode");
        r.shift_remove("agentMode");
        let mut tmux = r["tmux"].clone();
        tmux["window"] = json!(format!("{to}-{id}"));
        r.insert("tmux".into(), tmux);
        r.insert(
            "lastState".into(),
            json!({"state": "idle", "confidence": 0.6, "at": now, "source": "mesa"}),
        );
        true
    })
    .ok_or_else(|| {
        let message = format!("session {id}'s record does not read");
        fail(json, "invalid_config", &message)
    })?;
    // The old agent's hooks spoke for it, not for the new one.
    let _ = std::fs::remove_file(events_dir.join(format!("{id}.jsonl")));
    // So did its Chat's journal, whose modes have the names of the new one's.
    let journal = crate::sessions::host::session::journal_file(call, id);
    let aside = journal.with_extension("swapped");
    let _ = std::fs::rename(&journal, &aside);
    let reads = crate::bots::home::reads::of(&found);
    let launch = agents::Launch {
        defaults: &crate::agents::permission_modes::session_defaults(
            &ctx.config["agents"],
            text("permissionMode"),
        ),
        model: None,
        effort: None,
        reads: reads.as_deref(),
    };
    let command = |r: &Map<String, Value>| {
        let start = agents::Start {
            id: r.get("id").and_then(Value::as_str).unwrap_or(id),
            logs: &ctx.logs,
            agent_session_id: agent_session_id.as_deref(),
            goal: None,
            mode: None,
            disallowed: &[],
            dirs: &dirs,
        };
        agents::start_command(to, &launch, &start)
    };
    let start = crate::sessions::start::launch::Start {
        carried,
        additional: Vec::new(),
        worktree: None,
        project: dir.as_deref(),
        skills,
        codex_untrusted,
        command: &command,
        in_place: false,
    };
    let (record, warning) = match crate::sessions::start::launch::start(&ctx, swapped, &start) {
        Ok(done) => {
            let _ = std::fs::remove_file(&aside);
            done
        }
        Err((code, message)) => {
            let _ = std::fs::rename(&aside, &journal);
            crate::sessions::record::store::edit(sessions, id, |r| {
                for (k, v) in &before {
                    match v {
                        Some(v) => r.insert((*k).into(), v.clone()),
                        None => r.shift_remove(*k),
                    };
                }
                true
            });
            return Err(fail(json, code, &message));
        }
    };
    let target = format!(
        "={}:={}",
        found["tmux"]["session"].as_str().unwrap_or_default(),
        found["tmux"]["window"].as_str().unwrap_or_default()
    );
    let _ = crate::sessions::window::tmux::call(&ctx.socket, &["kill-window", "-t", &target]);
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
    let (receipt, unkept) = crate::sessions::start::receipt::guardrail_receipt(
        &ctx,
        &record,
        None,
        record["agent"].as_str(),
        None,
        &inputs,
        outputs,
        summary,
    )
    .ok_or_else(|| lost(json, id, "its receipt was not written"))?;
    let warning = crate::sessions::start::launch::join_warnings(warning, unkept);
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
    Ok(crate::cli::output::say_data(
        json,
        &Value::Object(data),
        &text,
    ))
}
