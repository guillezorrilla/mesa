//! A session's hook event log as sessions/signals/hook-events.ts `readHookEvents` reads it
//! (`sessions/events/<id>.jsonl`, oldest first by `at`), and what an event means as a state
//! (agents/claude/hook-state.ts, agents/codex/hook-state.ts). A log that is not UTF-8, a line
//! serde_json and JSON.parse could read apart, or times collate.rs cannot order go to the original.

use std::path::Path;

use serde_json::{Map, Value};

/// `readHookEvents(eventsDir, id)`: each line that parses with a text `event` and `at`.
pub fn read(dir: &Path, id: &str) -> Option<Vec<Map<String, Value>>> {
    if !crate::profile::is_session_id(id) {
        return Some(Vec::new());
    }
    let file = dir.join(format!("{id}.jsonl"));
    if !file.exists() {
        return Some(Vec::new());
    }
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let mut events = Vec::new();
    for line in text.split('\n') {
        if let Some(Value::Object(e)) = crate::state::parse_json(line)?
            && e.get("event").is_some_and(Value::is_string)
            && e.get("at").is_some_and(Value::is_string)
        {
            events.push(e);
        }
    }
    let at = |e: &Map<String, Value>| e["at"].as_str().unwrap_or_default().to_owned();
    for e in &events {
        crate::collate::locale_cmp(&at(e), "")?;
    }
    events.sort_by(|a, b| {
        crate::collate::locale_cmp(&at(a), &at(b)).unwrap_or(std::cmp::Ordering::Equal)
    });
    Some(events)
}

/// `parentHook`: not fired inside a subagent (no `agent_id` in an object payload).
pub fn parent(e: &Map<String, Value>) -> bool {
    match e.get("payload") {
        Some(Value::Object(p)) => !p.contains_key("agent_id"),
        _ => true,
    }
}

/// `String(value)` of a payload field, `None` where this does not print it as JS does.
fn js_string(v: &Value) -> Option<String> {
    Some(match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => crate::yaml::number(n.as_f64()?)?.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|i| {
                if i.is_null() {
                    Some(String::new())
                } else {
                    js_string(i)
                }
            })
            .collect::<Option<Vec<_>>>()?
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    })
}

/// The state one hook event of `agent` means: `Some(None)` for none, `None` for the original.
pub fn state(agent: &str, e: &Map<String, Value>) -> Option<Option<&'static str>> {
    let event = e.get("event").and_then(Value::as_str).unwrap_or_default();
    let payload = e.get("payload");
    // payloadField: a field of an object payload, as String() prints it.
    let field = |key: &str| -> Option<Option<String>> {
        match payload.and_then(|p| p.as_object()).and_then(|p| p.get(key)) {
            None => Some(None),
            Some(v) => Some(Some(js_string(v)?)),
        }
    };
    Some(match agent {
        "claude" => {
            let question = field("tool_name")?.as_deref() == Some("AskUserQuestion");
            match event {
                "SessionStart" | "Stop" => Some("idle"),
                "UserPromptSubmit" | "PostToolUse" | "StopContinued" => Some("working"),
                "PermissionRequest" if question => Some("waiting-question"),
                "PermissionRequest" => Some("waiting-permission"),
                "PreToolUse" => question.then_some("waiting-question"),
                "Notification" => (field("notification_type")?.as_deref() == Some("idle_prompt"))
                    .then_some("idle"),
                "SessionEnd" => {
                    let reason = field("reason")?.unwrap_or_default();
                    (!["clear", "resume"].contains(&reason.as_str())).then_some("done")
                }
                "StopFailure" => Some("failed"),
                _ => None,
            }
        }
        "codex" => match event {
            "SessionStart" | "Interrupt" | "Stop" => Some("idle"),
            "UserPromptSubmit" | "PostToolUse" | "StopContinued" => Some("working"),
            "PermissionRequest" => Some("waiting-permission"),
            "SessionEnd" => Some("done"),
            _ => None,
        },
        _ => None,
    })
}

/// `JSON.stringify(value)`, where serde_json writes it the same (numbers as JS prints them).
pub fn js_stringify(v: &Value) -> Option<String> {
    fn same(v: &Value) -> Option<Value> {
        Some(match v {
            Value::Number(n) => crate::yaml::number(n.as_f64()?)?,
            Value::Array(items) => Value::Array(items.iter().map(same).collect::<Option<_>>()?),
            Value::Object(m) => Value::Object(
                m.iter()
                    .map(|(k, x)| Some((k.clone(), same(x)?)))
                    .collect::<Option<_>>()?,
            ),
            other => other.clone(),
        })
    }
    let value = same(v)?;
    // JS puts integer-like keys first in an object; serde keeps the file's order.
    fn integer_keys(v: &Value) -> bool {
        match v {
            Value::Object(m) => {
                m.keys().any(|k| k.parse::<u32>().is_ok()) || m.values().any(integer_keys)
            }
            Value::Array(a) => a.iter().any(integer_keys),
            _ => false,
        }
    }
    (!integer_keys(&value)).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hook_states_as_core_reads_them() {
        let e = |event: &str, payload: Value| {
            let mut m = Map::new();
            m.insert("event".into(), json!(event));
            m.insert("payload".into(), payload);
            m
        };
        assert_eq!(
            state(
                "claude",
                &e("PreToolUse", json!({"tool_name": "AskUserQuestion"}))
            ),
            Some(Some("waiting-question"))
        );
        assert_eq!(
            state("claude", &e("SessionEnd", json!({"reason": ["clear"]}))),
            Some(None)
        );
        assert_eq!(
            state("codex", &e("Interrupt", json!(null))),
            Some(Some("idle"))
        );
        assert!(!parent(&e("Stop", json!({"agent_id": 1}))));
        assert_eq!(
            js_stringify(&json!({"a": [1.5, "x"]})).as_deref(),
            Some(r#"{"a":[1.5,"x"]}"#)
        );
    }
}
