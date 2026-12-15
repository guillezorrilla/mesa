//! `mesa answer` (sessions/service/answer.ts over sessions/answer/answer.ts `answerPrompt`): a
//! person's answer to the prompt a session's pane shows, its option's keys pressed or its typed
//! answer sent, kept in a receipt (kind `answer`); a Structured session's goes to its host.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail_with, say_data, usage_error};

/// A stale answer (`stale`): the prompt answered is no longer the one waiting.
fn stale(json: bool, message: &str) -> ExitCode {
    let message = format!("stale answer: {message}");
    fail_with(json, "usage", &message, Some(json!({"stale": true})))
}

/// What the answer's receipt needs, settled before anything is answered.
struct Parts {
    secrets: Vec<String>,
    /// The typed text as the receipt keeps it, and the command line with it shortened.
    kept: Option<(String, Vec<String>)>,
    argv: Vec<String>,
    vault: Result<std::path::PathBuf, String>,
    profile: String,
}

impl Parts {
    fn new(call: &Call, text: Option<&str>) -> Result<Parts, ExitCode> {
        let config = crate::profile::config::loaded(call)?;
        let secrets = crate::profile::config::secrets(&config);
        // The prelude read the command line as UTF-8, so it reads here too.
        let kept = text
            .map(|text| crate::receipts::write::receipt_text(text, &secrets).unwrap_or_default());
        let argv = match &kept {
            Some((_, argv)) => argv.clone(),
            None => crate::cli::dispatch::argv().unwrap_or_default(),
        };
        // A vault whose folder does not read takes no receipt: the answer goes on, warned.
        let vault = crate::receipts::write::vault_of(Some(&config))
            .unwrap_or_else(|| Err("no receipt: the vault does not read".into()));
        Ok(Parts {
            vault,
            profile: crate::profile::context::current(call),
            secrets,
            kept,
            argv,
        })
    }

    /// The answer kept in its receipt (service/answer.ts), then said: prompt `key` of record
    /// `r`, `(kind, summary)`, the option chosen and the answer as a person reads it.
    fn finish(
        self,
        call: &Call,
        r: &Value,
        key: &str,
        (kind, summary): (&str, &str),
        option_id: Option<&str>,
        given: &str,
    ) -> ExitCode {
        let id = r["id"].as_str().unwrap_or_default();
        let agent = r["agent"].as_str().unwrap_or_default();
        let asked = call.values.value("prompt");
        let mut inputs = Map::new();
        inputs.insert("session".into(), json!(id));
        inputs.insert(
            "via".into(),
            json!(call.values.value("via").unwrap_or("cli")),
        );
        if let Some(asked) = asked {
            inputs.insert("prompt".into(), json!(asked));
        }
        if let Some(option) = call.one("option") {
            inputs.insert("option".into(), json!(option));
        }
        if let Some((short, _)) = &self.kept {
            inputs.insert("text".into(), json!(short));
        }
        let recorded_answer = match (&self.kept, option_id) {
            (Some((short, _)), None) => short.clone(),
            _ => crate::shared::redact::text(given, &self.secrets),
        };
        let outputs = json!({
            "prompt": key,
            "kind": kind,
            "summary": crate::shared::redact::text(summary, &self.secrets),
            "answer": recorded_answer,
        });
        let action = crate::receipts::write::Action {
            kind_type: "action",
            kind: "answer",
            summary: format!(
                "Answered session {id}'s {kind} prompt: {}",
                option_id.unwrap_or("typed")
            ),
            project: r["project"].as_str().map(str::to_owned),
            session: Some(id.to_owned()),
            agent: (agent != "terminal").then(|| agent.to_owned()),
            inputs: Value::Object(inputs),
            outputs,
            ..Default::default()
        };
        let (receipt, warning) =
            crate::receipts::write::kept(self.vault, &self.profile, &self.argv, action);
        let mut data = Map::new();
        data.insert("answered".into(), json!(true));
        data.insert("session".into(), json!(id));
        data.insert("prompt".into(), json!(key));
        data.insert("kind".into(), json!(kind));
        if let Some(o) = option_id {
            data.insert("option".into(), json!(o));
        }
        data.insert("answer".into(), json!(given));
        data.insert("receipt".into(), receipt);
        let mut text = format!("answered {id}'s {kind}: {given}");
        if let Some(warning) = warning {
            text.push_str(&format!("\nwarning: {warning}"));
            data.insert("warning".into(), json!(warning));
        }
        say_data(call.json, &Value::Object(data), &text)
    }
}

/// A Structured session's answer, through its host (structured.ts).
fn structured(call: &Call, r: &Value, typed: Option<&str>) -> Option<ExitCode> {
    let json = call.json;
    let id = r["id"].as_str().unwrap_or_default();
    let Some(found) = crate::sessions::host::structured::found(call, r)? else {
        let message = format!("session {id} waits on no prompt Mesa can answer now");
        return Some(stale(json, &message));
    };
    let key = found.0.request_id.clone();
    if call.values.value("prompt").is_some_and(|a| a != key) {
        let message = format!("session {id} now waits on another prompt (see mesa prompt {id})");
        return Some(stale(json, &message));
    }
    let parts = match Parts::new(call, call.values.value("text")) {
        Ok(parts) => parts,
        Err(code) => return Some(code),
    };
    let answered = match crate::sessions::host::structured::answer(
        call,
        id,
        &found,
        call.one("option"),
        typed,
    )? {
        Ok(answered) => answered,
        Err(failed) => return Some(failed.print(json)),
    };
    let (waiting, prompt) = &found;
    let pending = prompt["status"] == "pending";
    // A pending prompt the host wrote has its kind and summary.
    let kind = if pending {
        prompt["kind"].as_str().unwrap_or_default()
    } else {
        "question"
    };
    let summary = if pending {
        prompt["summary"].as_str().unwrap_or_default()
    } else {
        waiting.tool.as_str()
    };
    let option = answered.option.as_deref();
    Some(parts.finish(call, r, &key, (kind, summary), option, &answered.answer))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let option = call.one("option");
    let text = call.values.value("text");
    let asked = call.values.value("prompt");
    let via = call.values.value("via").unwrap_or("cli");
    if !["cli", "app", "phone"].contains(&via) {
        return Some(usage_error(json, "--via must be one of cli, app, phone"));
    }
    if crate::profile::context::window_id().is_some() {
        let message = format!("only a person answers a prompt; answer it there (mesa attach {id})");
        return Some(usage_error(json, &message));
    }
    let typed = text.map(crate::shared::untrusted::typeable);
    if typed
        .as_deref()
        .is_some_and(|t| crate::shared::schema::js_trim(t).is_empty())
    {
        return Some(usage_error(json, "nothing to answer: the text is empty"));
    }
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    // lookups::session answered for a session with no record: one not got here does not read.
    let Some(r) = crate::sessions::record::store::get(Path::new(&dir), id) else {
        let file = Path::new(&dir).join(format!("{id}.json"));
        return Some(crate::profile::fresh::unread(&file).answer(json));
    };
    let r = Value::Object(r);
    if r["view"] == "structured" {
        return structured(call, &r, typed.as_deref());
    }
    if option.is_none() == text.is_none() {
        let message = if text.is_none() {
            "pass an option or --text"
        } else {
            "pass an option or --text, not both"
        };
        return Some(usage_error(json, message));
    }
    let read = match crate::sessions::answer::pending::read(call, id)? {
        Ok(read) => read,
        Err(failed) => return Some(failed.answer(json)),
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
    // Exactly one of an option and a text was given (refused above otherwise).
    let (keys, chosen): (Vec<&str>, _) = if typed.is_some() {
        let Some(free) = &prompt.free_text else {
            return Some(usage_error(
                json,
                "this prompt takes no typed answer; choose an option",
            ));
        };
        (vec![free.as_str()], None)
    } else {
        let option = option.unwrap_or_default();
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
        (found.keys.clone(), Some(found))
    };
    let parts = match Parts::new(call, text) {
        Ok(parts) => parts,
        Err(code) => return Some(code),
    };
    let r = &read.record;
    let agent = r["agent"].as_str().unwrap_or_default();
    // Pressed from here.
    let socket = crate::sessions::window::tmux::socket(call).unwrap_or_default();
    let target = (read.target.0.as_str(), read.target.1.as_str());
    for k in &keys {
        if let Err(failed) =
            crate::sessions::window::tmux::on_window(&socket, target, "send-keys", &[k])
        {
            return Some(failed.print(json));
        }
    }
    if let Some(typed) = &typed {
        let delay = crate::sessions::input::send::submit_delay(agent);
        if let Err(failed) =
            crate::sessions::window::tmux::send_text(&socket, target, typed, false, delay)
        {
            return Some(failed.print(json));
        }
    }
    let given = match chosen {
        Some(o) => o.option["label"].as_str().unwrap_or_default().to_owned(),
        None => typed.clone().unwrap_or_default(),
    };
    let option_id = chosen.and_then(|o| o.option["id"].as_str());
    let about = (prompt.kind, prompt.summary.as_str());
    Some(parts.finish(call, r, &key, about, option_id, &given))
}
