//! `mesa answer` (sessions/service/answer.ts over sessions/answer/answer.ts `answerPrompt`): a
//! person's answer to the prompt a session's pane shows, its option's keys pressed or its typed
//! answer sent, kept in a receipt (kind `answer`). A Structured session's, answered through its
//! host, is the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{fail_with, say_data, usage_error};

/// A stale answer (`stale`): the prompt answered is no longer the one waiting.
fn stale(json: bool, message: &str) -> ExitCode {
    let message = format!("stale answer: {message}");
    fail_with(json, "usage", &message, Some(json!({"stale": true})))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    let option = call.one("option");
    let text = call.values.value("text");
    let asked = call.values.value("prompt");
    let via = call.values.value("via").unwrap_or("cli");
    if !["cli", "app", "phone"].contains(&via) {
        return Some(usage_error(json, "--via must be one of cli, app, phone"));
    }
    if crate::profile::window_id().is_some() {
        let message = format!("only a person answers a prompt; answer it there (mesa attach {id})");
        return Some(usage_error(json, &message));
    }
    let typed = text.map(crate::untrusted::typeable);
    if typed
        .as_deref()
        .is_some_and(|t| crate::schema::js_trim(t).is_empty())
    {
        return Some(usage_error(json, "nothing to answer: the text is empty"));
    }
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::path(call, "sessions")?;
    if crate::records::get(Path::new(&dir), id)?.get("view") == Some(&json!("structured")) {
        return None;
    }
    if option.is_none() == text.is_none() {
        let message = if text.is_none() {
            "pass an option or --text"
        } else {
            "pass an option or --text, not both"
        };
        return Some(usage_error(json, message));
    }
    let read = match crate::pending::read(call, id)? {
        Ok(read) => read,
        Err(code) => return Some(code),
    };
    let Some((prompt, key)) = read.prompt else {
        return Some(stale(
            json,
            &format!("session {id} waits on no prompt Mesa can answer now"),
        ));
    };
    if asked.is_some_and(|a| a != key) {
        let message = format!("session {id} now waits on another prompt (see mesa prompt {id})");
        return Some(stale(json, &message));
    }
    // What is pressed, settled before the first key.
    let keys: Vec<&str>;
    let chosen = match (&typed, option) {
        (Some(_), _) => {
            let Some(free) = &prompt.free_text else {
                return Some(usage_error(
                    json,
                    "this prompt takes no typed answer; choose an option",
                ));
            };
            keys = vec![free.as_str()];
            None
        }
        (None, Some(option)) => {
            let Some(found) = prompt.options.iter().find(|o| o.option["id"] == option) else {
                let ids: Vec<&str> = prompt
                    .options
                    .iter()
                    .filter_map(|o| o.option["id"].as_str())
                    .collect();
                let message = format!(
                    "no option {option} on this prompt; choose one of: {}",
                    ids.join(", ")
                );
                return Some(usage_error(json, &message));
            };
            keys = found.keys.clone();
            Some(found)
        }
        (None, None) => return None,
    };
    let config = crate::config::open(call)?.ok()?;
    let secrets = crate::config::secrets(&config);
    let kept = match text {
        Some(text) => Some(crate::receipt_write::receipt_text(text, &secrets)?),
        None => None,
    };
    let argv = match &kept {
        Some((_, argv)) => argv.clone(),
        None => crate::dispatch::argv()?,
    };
    let vault = crate::receipt_write::vault_for(call)?;
    let profile = crate::profile::name(call)?;
    let r = &read.record;
    let agent = r["agent"].as_str()?;
    let project = r["project"].as_str()?.to_owned();
    // Pressed from here: nothing below goes to the original.
    let socket = crate::tmux::socket(call)?;
    let target = (read.target.0.as_str(), read.target.1.as_str());
    for k in &keys {
        if let Err(failed) = crate::tmux::on_window(&socket, target, "send-keys", &[k]) {
            return Some(failed.print(json));
        }
    }
    if let Some(typed) = &typed {
        let delay = crate::send::submit_delay(agent);
        if let Err(failed) = crate::tmux::send_text(&socket, target, typed, false, delay) {
            return Some(failed.print(json));
        }
    }
    let given = match (chosen, &typed) {
        (Some(o), _) => o.option["label"].as_str()?.to_owned(),
        (None, typed) => typed.clone()?,
    };
    let option_id = chosen.and_then(|o| o.option["id"].as_str());
    let mut inputs = Map::new();
    inputs.insert("session".into(), json!(id));
    inputs.insert("via".into(), json!(via));
    if let Some(asked) = asked {
        inputs.insert("prompt".into(), json!(asked));
    }
    if let Some(option) = option {
        inputs.insert("option".into(), json!(option));
    }
    if let Some((short, _)) = &kept {
        inputs.insert("text".into(), json!(short));
    }
    let recorded_answer = match (&kept, option_id) {
        (Some((short, _)), None) => short.clone(),
        _ => crate::redact::text(&given, &secrets),
    };
    let outputs = json!({
        "prompt": key,
        "kind": prompt.kind,
        "summary": crate::redact::text(&prompt.summary, &secrets),
        "answer": recorded_answer,
    });
    let action = crate::receipt_write::Action {
        kind_type: "action",
        kind: "answer",
        summary: format!(
            "Answered session {id}'s {} prompt: {}",
            prompt.kind,
            option_id.unwrap_or("typed")
        ),
        project: Some(project),
        session: Some(id.to_owned()),
        agent: (agent != "terminal").then(|| agent.to_owned()),
        inputs: Value::Object(inputs),
        outputs,
        ..Default::default()
    };
    let (receipt, warning) = crate::receipt_write::kept(vault, &profile, &argv, action);
    let mut data = Map::new();
    data.insert("answered".into(), json!(true));
    data.insert("session".into(), json!(id));
    data.insert("prompt".into(), json!(key));
    data.insert("kind".into(), json!(prompt.kind));
    if let Some(o) = option_id {
        data.insert("option".into(), json!(o));
    }
    data.insert("answer".into(), json!(given));
    data.insert("receipt".into(), receipt);
    let mut text = format!("answered {id}'s {}: {given}", prompt.kind);
    if let Some(warning) = warning {
        text.push_str(&format!("\nwarning: {warning}"));
        data.insert("warning".into(), json!(warning));
    }
    Some(say_data(json, &Value::Object(data), &text))
}
