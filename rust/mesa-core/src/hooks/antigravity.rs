//! `mesa hook antigravity`: its PreInvocation hook's transient instruction (end-signals.ts
//! `antigravityInstruction`), printed as hook JSON: for the native conversation this window owns,
//! the Mesa pointer, and the Decision model's ready advice for a saved goal after it.

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::hooks::pointer::{cwd_of, started_pointer};

pub fn answer(call: &Call, payload: &str) -> Option<ExitCode> {
    // Hook failures must not block the provider's model call: one is no instruction.
    let instruction = instruction(call, payload).flatten();
    let data = json!({"delivered": instruction.is_some()});
    let text = match &instruction {
        Some(words) => json!({"injectSteps": [{"ephemeralMessage": words}]}),
        None => json!({}),
    };
    Some(say_data(call.json, &data, &text.to_string()))
}

/// `antigravityInstruction`: `Some(None)` when there is none, `None` for the original.
fn instruction(call: &Call, payload: &str) -> Option<Option<String>> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let profile = crate::profile::context::current(call);
    let Some(started) = crate::sessions::record::store::caller(&profile, Path::new(&dir))?.0 else {
        return Some(None);
    };
    let started = Value::Object(started);
    if started["agent"] != "antigravity" || started.get("endedAt").is_some() {
        return Some(None);
    }
    let conversation = match crate::shared::js_json::parse_lossy(payload) {
        Some(Value::Object(p)) => p.get("conversationId").cloned(),
        _ => None,
    };
    let id = started["id"].as_str()?;
    let owned = match started["agentSessionId"].as_str() {
        Some(owned) => Some(owned.to_owned()),
        None => {
            let logs = crate::profile::context::path_of(call, "logs");
            first_conversation(&format!("{logs}/{id}.agy.log"))
        }
    };
    let Some(owned) = owned.filter(|o| conversation.as_ref().and_then(Value::as_str) == Some(o))
    else {
        return Some(None);
    };
    let Some(cwd) = cwd_of(call, &started)? else {
        return Some(None);
    };
    let config = crate::hooks::command::config_if_any(call)?;
    let held = if started.get("agentSessionId").is_some() {
        started
    } else {
        let updated = crate::sessions::record::store::update(Path::new(&dir), id, |current| {
            if current.contains_key("agentSessionId") || current.contains_key("endedAt") {
                Vec::new()
            } else {
                vec![("agentSessionId", Some(json!(owned)))]
            }
        })?;
        Value::Object(updated.ok()?)
    };
    if held.get("endedAt").is_some() || held["agentSessionId"] != owned.as_str() {
        return Some(None);
    }
    let pointer = started_pointer(call, &held, &cwd, &config)?;
    // The saved goal's ready answer after it: read only, never asked (advise's readyOnly).
    let advice = crate::decisions::advice::advise(call, held.as_object()?, None, true);
    Some(Some(match advice {
        Some(advice) => format!("{pointer}\n{advice}"),
        None => pointer,
    }))
}

/// antigravity/log.ts `antigravitySessionId`: the first conversation the window's log says it
/// created, within its first MiB.
pub(crate) fn first_conversation(log: &str) -> Option<String> {
    conversation(log, false)
}

/// `antigravitySessionId`: the first conversation the log names, or with `newest` the last (a
/// later /clear), within its first MiB.
pub(crate) fn conversation(log: &str, newest: bool) -> Option<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(log)
        .ok()?
        .take(1024 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = String::from_utf8_lossy(&bytes);
    const MARK: &str = "Created conversation ";
    let mut ids = text.match_indices(MARK).filter_map(|(at, _)| {
        let id = text.get(at + MARK.len()..at + MARK.len() + 36)?;
        let shape = id.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_digit() || ('a'..='f').contains(&c),
        });
        shape.then(|| id.to_owned())
    });
    if newest { ids.last() } else { ids.next() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_created_conversation_owns_the_window() {
        let dir = std::env::temp_dir().join(format!("agy-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("x.agy.log");
        let a = "0123abcd-0000-4000-8000-00000000000a";
        let text = format!(
            "Created conversation 0123ABCD-x\nCreated conversation {a}\nCreated conversation 0123abcd-0000-4000-8000-00000000000b\n"
        );
        std::fs::write(&log, text).unwrap();
        assert_eq!(
            first_conversation(log.to_str().unwrap()).as_deref(),
            Some(a)
        );
        assert_eq!(first_conversation("/nonexistent/x.agy.log"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
