//! A person's input into a session's terminal (sessions/service/terminal.ts over
//! sessions/input/terminal-input.ts): `mesa type`, a line through the guardrail into a plain
//! terminal session, then Enter (`typeLine`), and `mesa keys`, keys pressed by tmux name in any
//! session (`pressKeys`). Each keeps a receipt when the guardrail stopped or was overridden, or
//! when another surface (`via`, the phone) sent it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail_with, say_data, usage_error};
use crate::sessions::record::store::GENERAL_PROJECT;

/// terminal-keys.ts NAMED_KEYS.
const NAMED_KEYS: [&str; 7] = ["Escape", "Tab", "Enter", "Up", "Down", "Left", "Right"];

/// terminal-keys.ts `isTerminalKey`: a named key, or Ctrl and a letter (`C-c`).
pub fn is_terminal_key(key: &str) -> bool {
    NAMED_KEYS.contains(&key)
        || (key.len() == 3 && key.starts_with("C-") && key.as_bytes()[2].is_ascii_lowercase())
}

/// general.ts `projectScope`: none for the general project.
fn scope(project: &str) -> Option<&str> {
    (project != GENERAL_PROJECT).then_some(project)
}

/// `terminalWindow`: a person (no Mesa window), the record (`store.get`), a plain terminal
/// unless `keys`, and its live window. `Err` is core's refusal; `None` the original's.
fn terminal_window(call: &Call, id: &str, keys: bool) -> Option<Result<Value, ExitCode>> {
    let json = call.json;
    if crate::profile::context::window_id().is_some() {
        let message = format!("only a person types into a terminal (mesa attach {id})");
        return Some(Err(usage_error(json, &message)));
    }
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(Err(code));
    }
    let dir = crate::profile::context::path(call, "sessions")?;
    let r = match crate::sessions::record::store::find(Path::new(&dir), id)? {
        Ok(Some(r)) => Value::Object(r),
        _ => {
            let message = format!("no session {id}");
            return Some(Err(crate::cli::output::fail(json, "not_found", &message)));
        }
    };
    if r["agent"] != "terminal" && !keys {
        let message = format!("session {id} runs an agent; mesa send types into it");
        return Some(Err(usage_error(json, &message)));
    }
    let pane = match crate::sessions::window::tmux::found_window(call, &r) {
        Ok(pane) => pane,
        Err(failed) => return Some(Err(failed.print(json))),
    };
    if crate::shared::formats::js_json::truthy(&r["endedAt"])
        || pane.is_none_or(|p| p["dead"] == true)
    {
        return Some(Err(crate::sessions::record::store::session_ended(json)));
    }
    Some(Ok(r))
}

/// The record's window (`windowOf`).
fn target(r: &Value) -> (&str, &str) {
    (
        r["tmux"]["session"].as_str().unwrap_or_default(),
        r["tmux"]["window"].as_str().unwrap_or_default(),
    )
}

/// `mesa keys <session> <keys...>` (terminal.ts `keys`).
pub fn keys(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    let keys = call.rest("keys");
    let via = call.values.value("via");
    let bad: Vec<&str> = keys
        .iter()
        .map(String::as_str)
        .filter(|k| !is_terminal_key(k))
        .collect();
    if keys.is_empty() || !bad.is_empty() {
        let what = if bad.is_empty() {
            "no keys".to_owned()
        } else {
            format!("unknown keys {}", bad.join(", "))
        };
        let message =
            format!("{what}: pass Escape, Tab, Enter, Up, Down, Left, Right or C-<letter>");
        return Some(usage_error(json, &message));
    }
    // Where a kept receipt goes, settled before a key is pressed.
    let vault = match via {
        Some(_) => Some(crate::receipts::write::vault_for(call)?),
        None => None,
    };
    let r = match terminal_window(call, id, true)? {
        Ok(r) => r,
        Err(code) => return Some(code),
    };
    let socket = crate::sessions::window::tmux::socket(call)?;
    for key in keys {
        if let Err(failed) =
            crate::sessions::window::tmux::on_window(&socket, target(&r), "send-keys", &[key])
        {
            return Some(failed.print(json));
        }
    }
    let mut data = json!({"session": id, "keys": keys});
    let text = format!("pressed {} in {id}", keys.join(" "));
    let (Some(vault), Some(via)) = (vault, via) else {
        data["receipt"] = Value::Null;
        return Some(say_data(json, &data, &text));
    };
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "guardrail",
        summary: format!("Pressed {} in session {id}", keys.join(" ")),
        project: scope(r["project"].as_str().unwrap_or(GENERAL_PROJECT)).map(str::to_owned),
        session: Some(id.to_owned()),
        inputs: json!({"session": id, "keys": keys, "via": via}),
        outputs: json!({"via": via}),
        ..Default::default()
    };
    let profile = crate::profile::context::name(call)?;
    let argv = crate::cli::dispatch::argv()?;
    let kept = crate::receipts::write::kept(vault, &profile, &argv, action);
    Some(crate::receipts::write::recorded(json, data, &text, kept))
}

/// `mesa type <session> <line>` (terminal.ts `type`): the line typed as it reads untrusted
/// text (`typeable`), past the guardrail as a send is, then Enter.
pub fn type_line(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    let line = call.one("line")?;
    let force = call.values.given("force");
    let yes = call.values.given("yes");
    let via = call.values.value("via");
    let typed = crate::shared::text::untrusted::typeable(line);
    if crate::shared::formats::schema::js_trim(&typed).is_empty() {
        return Some(usage_error(json, "nothing to type: the line is empty"));
    }
    let r = match terminal_window(call, id, false)? {
        Ok(r) => r,
        Err(code) => return Some(code),
    };
    let project = r["project"].as_str()?;
    let scoped = scope(project);
    // What a kept receipt needs, settled before the gate logs.
    let receipt = if crate::decisions::guardrail::check(call, &typed, scoped)?.verdict == "allow"
        && via.is_none()
    {
        None
    } else {
        let config = match crate::profile::config::open(call)? {
            Ok(config) => config,
            Err(code) => return Some(code),
        };
        let secrets = crate::profile::config::secrets(&config);
        let (short, argv) = crate::receipts::write::receipt_text(line, &secrets)?;
        let vault = crate::receipts::write::vault_for(call)?;
        Some((
            short,
            argv,
            vault,
            secrets,
            crate::profile::context::name(call)?,
        ))
    };
    let socket = crate::sessions::window::tmux::socket(call)?;
    // Gated from here: nothing below goes to the original.
    let (check, gate) =
        crate::decisions::guardrail::gate::pass(call, "send", id, &typed, scoped, true)?;
    let action = |summary: String, status: &'static str, project: Option<&str>, outputs: Value| {
        let (short, ..) = receipt.as_ref()?;
        let mut inputs = Map::new();
        inputs.insert("session".into(), json!(id));
        inputs.insert("line".into(), json!(short));
        inputs.insert("force".into(), json!(force));
        if yes {
            inputs.insert("yes".into(), json!(true));
        }
        if let Some(via) = via {
            inputs.insert("via".into(), json!(via));
        }
        Some(crate::receipts::write::Action {
            kind_type: "action",
            kind: "guardrail",
            summary,
            project: project.map(str::to_owned),
            session: Some(id.to_owned()),
            status,
            decisions: crate::receipts::decision_entries::decision_entries(&check.decision),
            inputs: Value::Object(inputs),
            outputs,
            ..Default::default()
        })
    };
    let override_ = match gate {
        crate::decisions::guardrail::gate::Gate::Through(o) => o,
        crate::decisions::guardrail::gate::Gate::Blocked(message) => {
            // recorder.ts `failed`: the scope (store.find's record) names the project as it is.
            if let Some((_, argv, Ok(vault), secrets, profile)) = &receipt {
                let error = json!({"code": "guardrail_blocked", "message": crate::shared::text::redact::text(&message, secrets)});
                let summary = format!("Could not type into terminal {id}");
                if let Some(a) = action(summary, "blocked", Some(project), json!({"error": error}))
                {
                    crate::receipts::write::write(
                        vault,
                        profile,
                        argv,
                        a,
                        crate::shared::state::now_ms(),
                    );
                }
            }
            return Some(fail_with(
                json,
                "guardrail_blocked",
                &message,
                Some(check.value()),
            ));
        }
    };
    if let Err(failed) =
        crate::sessions::window::tmux::send_text(&socket, target(&r), &typed, true, 0)
    {
        return Some(failed.print(json));
    }
    let chars = typed.chars().count();
    let mut data = json!({"typed": true, "session": id, "project": project, "chars": chars});
    if let Some(o) = override_ {
        data["override"] = json!(o);
    }
    let text = format!("typed {chars} characters into {id}");
    let kept = match receipt
        .clone()
        .filter(|_| override_.is_some() || via.is_some())
    {
        Some((_, argv, vault, _, profile)) => {
            let mut outputs = json!({"chars": chars});
            if let Some(o) = override_ {
                outputs["override"] = json!(o);
            }
            if let Some(via) = via {
                outputs["via"] = json!(via);
            }
            let summary = format!("Typed {chars} characters into terminal {id}");
            match action(summary, "", scoped, outputs) {
                Some(a) => crate::receipts::write::kept(vault, &profile, &argv, a),
                None => (Value::Null, None),
            }
        }
        None => (Value::Null, None),
    };
    Some(crate::receipts::write::recorded(json, data, &text, kept))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_key_is_named_or_ctrl_and_a_letter() {
        assert!(is_terminal_key("Enter") && is_terminal_key("C-c"));
        assert!(!is_terminal_key("C-C") && !is_terminal_key("enter") && !is_terminal_key("C-"));
    }
}
