//! `mesa send` (sessions/service/input.ts `send` over sessions/input/send.ts `sendPrompt`): a
//! prompt typed into a live session's agent, or handed to a Structured session's host, then its
//! `send` event (and the sender's `sent`). Every refusal is settled before anything is typed; the
//! guardrail's stop or override keeps a receipt and a Decision log line. A sleeping session to
//! wake and a background session's view to open are the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{fail, fail_with, say_data, usage_error};
use crate::records::GENERAL_PROJECT;

/// states.ts WAITING_STATES.
pub fn waiting(r: &Value) -> bool {
    matches!(
        r["lastState"]["state"].as_str(),
        Some("waiting-permission" | "waiting-question")
    )
}

/// caller.ts `callerOf`: this profile's session whose window this runs in (`Err` when its record
/// does not read here), and whether it runs in any Mesa window.
pub fn caller(call: &Call, dir: &Path) -> Option<(Option<Value>, bool)> {
    let Some(id) = crate::profile::window_id() else {
        return Some((None, false));
    };
    let profile = crate::profile::name(call)?;
    let window_profile = std::env::var("MESA_PROFILE").unwrap_or_else(|_| profile.clone());
    if window_profile != profile {
        return Some((None, true));
    }
    Some((find(dir, &id)?, true))
}

/// `store.find`: none for an id that is not a session's or has no record; `None` when one does
/// not read here.
pub fn find(dir: &Path, id: &str) -> Option<Option<Value>> {
    if !crate::profile::is_session_id(id) {
        return Some(None);
    }
    crate::records::find(dir, id)?
        .ok()
        .map(|r| r.map(Value::Object))
}

/// The line a prompt from another session starts with (send.ts `header`).
fn header(sender: &Value) -> String {
    let id = sender["id"].as_str().unwrap_or_default();
    let project =
        crate::records::project_label(sender["project"].as_str().unwrap_or(GENERAL_PROJECT));
    format!(
        "[mesa] from session {id} ({project}), an agent, not the person. Reply only if it asks for an answer: mesa send {id} \"<reply>\""
    )
}

/// The agent's pause between typed text and its Enter (agents.ts `submitDelayMs`).
pub fn submit_delay(agent: &str) -> u64 {
    if agent == "claude" { 0 } else { 300 }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    let prompt = call.one("prompt")?;
    let force = call.values.given("force");
    let from = call.values.value("from");
    let no_from = call.values.given("no-from");
    let dir = crate::profile::path(call, "sessions")?;
    let dir = Path::new(&dir);
    let r = Value::Object(crate::records::get(dir, id)?);
    // ensureBackgroundView: a background session with no live view gets one, the original's.
    let over = crate::js_json::truthy(&r["endedAt"])
        || matches!(
            r["lastState"]["state"].as_str(),
            Some("done" | "failed" | "stopped")
        );
    if crate::js_json::truthy(&r["backgroundId"]) && !over {
        let pane = crate::tmux::find_window(call, &r)?;
        if !pane.is_some_and(|p| p["dead"] != true) {
            return None;
        }
    }
    let typed = crate::untrusted::typeable(prompt);
    let empty = crate::schema::js_trim(&typed).is_empty();
    // wakeFirst: a sleeping session is woken, the original's.
    if crate::js_json::truthy(&r["sleeping"]) && !empty {
        return None;
    }
    if empty {
        return Some(usage_error(json, "nothing to send: the prompt is empty"));
    }
    if r["agent"] == "terminal" {
        let message = format!("session {id} is a plain terminal; type into it directly");
        return Some(usage_error(json, &message));
    }
    if r["kind"] == "run" {
        let message = format!(
            "session {id} is a skill run (mesa run), which takes no prompt: its agent reads no input and ends by itself"
        );
        return Some(usage_error(json, &message));
    }
    // senderOf
    if no_from && from.is_some() {
        return Some(usage_error(json, "pass --from or --no-from, not both"));
    }
    if from == Some("") {
        return Some(usage_error(json, "--from needs a session id"));
    }
    let (window, in_window) = caller(call, dir)?;
    let sender = match from {
        Some(from) => {
            let Some(found) = find(dir, from)? else {
                let message = format!("no session {from} to send from; see mesa sessions");
                return Some(fail(json, "not_found", &message));
            };
            if crate::js_json::truthy(&found["endedAt"]) {
                let message =
                    format!("session {from} has ended, so a reply to it would go nowhere");
                return Some(usage_error(json, &message));
            }
            Some(found)
        }
        None if !no_from
            && !window
                .as_ref()
                .is_some_and(|w| crate::js_json::truthy(&w["endedAt"])) =>
        {
            window.clone()
        }
        None => None,
    };
    if sender.as_ref().is_some_and(|s| s["id"] == id) {
        return Some(usage_error(
            json,
            &format!("session {id} cannot send to itself"),
        ));
    }
    let Some(pane) = crate::tmux::find_window(call, &r)?.filter(|p| p["dead"] != true) else {
        return Some(crate::records::session_ended(json));
    };
    let command = pane["command"].as_str().unwrap_or_default();
    if !force && crate::tmux::is_shell(command) {
        let message = format!("session {id} runs {command}, not its agent; --force sends anyway");
        return Some(usage_error(json, &message));
    }
    let agent = sender.is_some() || window.is_some() || in_window;
    if waiting(&r) && (agent || !force) {
        let state = r["lastState"]["state"].as_str().unwrap_or_default();
        let message = if agent {
            format!("session {id} is {state}; a person answers it there (mesa attach {id})")
        } else {
            format!("session {id} is {state}; answer it there (mesa attach {id}), or --force")
        };
        return Some(usage_error(json, &message));
    }
    let project = r["project"].as_str()?;
    let scope = (project != GENERAL_PROJECT).then_some(project);
    let structured = r["view"] == "structured";
    let hosts = crate::profile::path(call, "hosts")?;
    let socket = crate::tmux::socket(call)?;
    let target = (
        r["tmux"]["session"].as_str()?,
        r["tmux"]["window"].as_str()?,
    );
    let delay = submit_delay(r["agent"].as_str()?);
    // A stop or an override keeps a receipt: what it needs is settled before the gate logs.
    let receipt = if crate::guardrail::check(call, &typed, scope)?.0 == "allow" {
        None
    } else {
        let config = crate::config::open(call)?.ok()?;
        let secrets = crate::config::secrets(&config);
        let (short, argv) = crate::receipt_write::receipt_text(prompt, &secrets)?;
        let vault = crate::receipt_write::vault_for(call)?;
        Some((short, argv, vault, secrets, crate::profile::name(call)?))
    };
    let overrides = crate::guardrail::Overrides {
        force,
        yes: call.values.given("yes"),
        confirm: !json && std::io::IsTerminal::is_terminal(&std::io::stdin()),
    };
    // Gated from here: nothing below goes to the original.
    let gated = crate::guardrail::gate(call, "send", id, &typed, scope, &overrides)?;
    // The send's receipt (input.ts `send`'s record): its inputs, and who it is about.
    let action = |summary: String, status: &'static str, outputs: Value| {
        let (short, ..) = receipt.as_ref()?;
        let mut inputs = Map::new();
        inputs.insert("session".into(), json!(id));
        inputs.insert("prompt".into(), json!(short));
        inputs.insert("force".into(), json!(force));
        if overrides.yes {
            inputs.insert("yes".into(), json!(true));
        }
        if let Some(from) = from {
            inputs.insert("from".into(), json!(from));
        }
        if no_from {
            inputs.insert("noFrom".into(), json!(true));
        }
        Some(crate::receipt_write::Action {
            kind_type: "action",
            kind: "guardrail",
            summary,
            project: Some(project.to_owned()),
            session: Some(id.to_owned()),
            agent: (r["agent"] != "terminal")
                .then(|| r["agent"].as_str().unwrap_or_default().to_owned()),
            actor: window
                .as_ref()
                .and_then(|w| w["id"].as_str())
                .map(str::to_owned),
            status,
            decisions: crate::receipt_write::decision_entries(&gated.decision),
            inputs: Value::Object(inputs),
            outputs,
        })
    };
    let override_ = match gated.passed {
        Ok(o) => o,
        Err((message, details)) => {
            // recorder.ts `failed`: a guardrail stop keeps its receipt, written or not.
            if let Some((_, argv, Ok(vault), secrets, profile)) = &receipt {
                let error = json!({"code": "guardrail_blocked", "message": crate::redact::text(&message, secrets)});
                let summary = format!("Could not send to session {id}");
                if let Some(a) = action(summary, "blocked", json!({"error": error})) {
                    crate::receipt_write::write(vault, profile, argv, a, crate::state::now_ms());
                }
            }
            return Some(fail_with(
                json,
                "guardrail_blocked",
                &message,
                Some(details),
            ));
        }
    };
    let text = match &sender {
        Some(s) => format!("{}\n{typed}", header(s)),
        None => typed.clone(),
    };
    let mut queued = false;
    if structured {
        let socket = Path::new(&hosts).join(format!("{id}.sock"));
        let request = crate::js_json::compact(&json!({"type": "send", "text": text}));
        let Some(reply) = crate::host::ask(&socket, &request).filter(|r| !r.is_null()) else {
            return Some(crate::records::session_ended(json));
        };
        if !crate::js_json::truthy(&reply["ok"]) {
            let error = crate::host::js_string(&reply["error"]);
            if !crate::js_json::truthy(&reply["unsure"]) {
                let details = json!({"safeNoSend": true});
                let message = format!("session {id}: {error}; send again");
                return Some(fail_with(json, "not_found", &message, Some(details)));
            }
            let message = format!("session {id}: {error}; it may have been sent");
            return Some(fail(json, "agent_unavailable", &message));
        }
        queued = reply["queued"] == true;
    } else if let Err(failed) = crate::tmux::send_text(&socket, target, &text, true, delay) {
        if failed.code == "agent_unavailable" {
            return Some(crate::records::session_ended(json));
        }
        return Some(failed.print(json));
    }
    let chars = typed.chars().count();
    let at = crate::state::now_iso();
    let mut problems = Vec::new();
    let mut event = Map::new();
    event.insert("type".into(), json!("send"));
    event.insert("at".into(), json!(at));
    event.insert("chars".into(), json!(chars));
    if let Some(s) = &sender {
        event.insert("from".into(), s["id"].clone());
    }
    let received = add_event(dir, id, Value::Object(event), &mut problems);
    if let Some(s) = &sender {
        let sid = s["id"].as_str()?;
        if received {
            let sent = json!({"type": "sent", "at": at, "chars": chars, "to": id});
            add_event(dir, sid, sent, &mut problems);
        } else {
            problems.push(format!("no sent event on {sid}"));
        }
    }
    let from_id = sender
        .as_ref()
        .map(|s| s["id"].clone())
        .unwrap_or(Value::Null);
    let mut data = Map::new();
    data.insert("sent".into(), json!(true));
    data.insert("session".into(), json!(id));
    data.insert("from".into(), from_id.clone());
    data.insert("chars".into(), json!(chars));
    if let Some(o) = override_ {
        data.insert("override".into(), json!(o));
    }
    if queued {
        data.insert("queued".into(), json!(true));
    }
    // recorder.ts `succeeded`: an override keeps the send's receipt (keepSuccess).
    let mut kept = Value::Null;
    let mut receipt_warning = None;
    if let (Some(o), Some((_, argv, vault, _, profile))) = (override_, receipt.clone()) {
        let mut summary = format!("Sent {chars} characters to session {id}");
        if let Some(from) = from_id.as_str() {
            summary.push_str(&format!(" from {from}"));
        }
        let outputs = json!({"chars": chars, "from": from_id, "override": o});
        if let Some(a) = action(summary, "", outputs) {
            (kept, receipt_warning) = crate::receipt_write::kept(vault, &profile, &argv, a);
        }
    }
    data.insert("receipt".into(), kept);
    let mut text = format!("sent {chars} characters to {id}");
    if let Some(from) = from_id.as_str() {
        text.push_str(&format!(" from {from}"));
    }
    if queued {
        text.push_str(", queued until its turn ends");
    }
    let typed_warning = (!problems.is_empty()).then(|| {
        format!(
            "the prompt was typed, but {}; do not send it again",
            problems.join("; ")
        )
    });
    let warnings: Vec<String> = typed_warning.into_iter().chain(receipt_warning).collect();
    if !warnings.is_empty() {
        let warning = warnings.join("; ");
        text.push_str(&format!("\nwarning: {warning}"));
        data.insert("warning".into(), json!(warning));
    }
    Some(say_data(json, &Value::Object(data), &text))
}

/// send.ts `addEvent`: one event onto record `id` under its lock, or why not as a problem.
pub fn add_event(dir: &Path, id: &str, event: Value, problems: &mut Vec<String>) -> bool {
    let kind = event["type"].as_str().unwrap_or_default().to_owned();
    let added = crate::records::update(dir, id, |current| {
        let mut events = current
            .get("events")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        events.push(event);
        vec![("events", Some(Value::Array(events)))]
    });
    let why = match added {
        Some(Ok(_)) => return true,
        Some(Err(message)) => message,
        None => "its record is locked by another mesa process".to_owned(),
    };
    problems.push(format!("no {kind} event on {id} ({why})"));
    false
}
