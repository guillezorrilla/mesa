//! A session's hook event log as sessions/signals/hook-events.ts `readHookEvents` reads it
//! (`sessions/events/<id>.jsonl`, oldest first by `at`), and what an event means as a state
//! (agents/claude/hook-state.ts, agents/codex/hook-state.ts). A line with a broken character still
//! reads (`js_json::parse_lossy`); one that is not JSON is skipped.

use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use serde_json::{Map, Value};

use crate::cli::output::Failure;

/// `readHookEvents(eventsDir, id)`: each line that parses with a text `event` and `at`.
pub fn read(dir: &Path, id: &str) -> Option<Vec<Map<String, Value>>> {
    read_tail(dir, id, None)
}

/// `readHookEvents(eventsDir, id, maxBytes)`: a log past `max` bytes read from its last `max`,
/// from the first whole line in them.
pub fn read_tail(dir: &Path, id: &str, max: Option<u64>) -> Option<Vec<Map<String, Value>>> {
    if !crate::profile::context::is_session_id(id) {
        return Some(Vec::new());
    }
    let file = dir.join(format!("{id}.jsonl"));
    if !file.exists() {
        return Some(Vec::new());
    }
    let size = std::fs::metadata(&file).ok()?.len();
    let text = match max {
        Some(max) if size > max => {
            let mut f = std::fs::File::open(&file).ok()?;
            f.seek(SeekFrom::Start(size - max)).ok()?;
            let mut bytes = Vec::new();
            f.take(max).read_to_end(&mut bytes).ok()?;
            let text = String::from_utf8_lossy(&bytes).into_owned();
            match text.find('\n') {
                Some(at) => text[at + 1..].to_owned(),
                None => text,
            }
        }
        _ => {
            let bytes = crate::shared::state::steady(|| std::fs::read(&file)).ok()?;
            String::from_utf8_lossy(&bytes).into_owned()
        }
    };
    let mut events = Vec::new();
    for line in text.split('\n') {
        if let Some(Value::Object(e)) = crate::shared::formats::js_json::parse_lossy(line)
            && e.get("event").is_some_and(Value::is_string)
            && e.get("at").is_some_and(Value::is_string)
        {
            events.push(e);
        }
    }
    let at = |e: &Map<String, Value>| e["at"].as_str().unwrap_or_default().to_owned();
    events.sort_by(|a, b| crate::shared::text::collate::locale_cmp(&at(a), &at(b)));
    Some(events)
}

/// Whether session `id`'s log has an event named `event`, read no further than the first.
pub fn has(dir: &Path, id: &str, event: &str) -> Option<bool> {
    let file = dir.join(format!("{id}.jsonl"));
    if !crate::profile::context::is_session_id(id) || !file.exists() {
        return Some(false);
    }
    let mut log = std::io::BufReader::new(std::fs::File::open(file).ok()?);
    let mut line = Vec::new();
    while log.read_until(b'\n', &mut line).ok()? > 0 {
        let said = crate::shared::formats::js_json::parse_lossy(&String::from_utf8_lossy(&line));
        if said.is_some_and(|e| e["event"] == event) {
            return Some(true);
        }
        line.clear();
    }
    Some(false)
}

/// `scanHookEvents` from `offset`: each complete line after it that is an event (from 0 when the
/// log is now shorter), and the offset after the last; `offset` itself with no log. `None` when
/// unsure.
pub fn scan(dir: &Path, id: &str, offset: u64) -> Option<(Vec<Map<String, Value>>, u64)> {
    let file = dir.join(format!("{id}.jsonl"));
    if !crate::profile::context::is_session_id(id) || !file.exists() {
        return Some((Vec::new(), offset));
    }
    let mut log = std::fs::File::open(&file).ok()?;
    let size = log.metadata().ok()?.len();
    let start = if offset <= size { offset } else { 0 };
    log.seek(SeekFrom::Start(start)).ok()?;
    let mut tail = Vec::new();
    log.read_to_end(&mut tail).ok()?;
    let complete = tail.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let mut found = Vec::new();
    for line in tail[..complete].split(|b| *b == b'\n') {
        let line = String::from_utf8_lossy(line);
        if let Some(event) = crate::sessions::native::history::parsed(&line)?
            && event.get("event").is_some_and(Value::is_string)
            && event.get("at").is_some_and(Value::is_string)
        {
            found.push(event);
        }
    }
    Some((found, start + complete as u64))
}

/// One event's `line` added to session `id`'s log in `dir`, the folder made first.
pub fn append(dir: &Path, id: &str, line: &Map<String, Value>) -> Result<(), Failure> {
    let failed = |e: &std::io::Error, call: &str, path: &Path| {
        let shown = path.display().to_string();
        Failure::internal(crate::shared::state::node_error(e, call, &shown))
    };
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(|e| failed(&e, "mkdir", dir))?;
    let log = dir.join(format!("{id}.jsonl"));
    let text = crate::shared::formats::js_json::compact(&Value::Object(line.clone()));
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .and_then(|mut file| file.write_all(format!("{text}\n").as_bytes()))
        .map_err(|e| failed(&e, "open", &log))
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
        Value::Number(n) => crate::shared::formats::yaml::number(n.as_f64()?)?.to_string(),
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

/// Whether a Claude Code `StopFailure` ended its turn on a usage limit: its `error`, or its last
/// message (usage/limits/message.rs).
fn limited(error: &Option<String>, said: &Option<String>) -> bool {
    crate::usage::limits::message::claude_turn(error.as_deref(), said.as_deref(), 0).is_some()
}

/// Whether a Codex PermissionRequest asks nobody, as its own review answers it (`mesa hook` marks it).
pub fn self_reviewed(e: &Map<String, Value>) -> bool {
    e.get("selfReviewed") == Some(&Value::Bool(true))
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
                // A turn that ended on a usage limit waits for its reset at the prompt: idle.
                "StopFailure" if limited(&field("error")?, &field("last_assistant_message")?) => {
                    Some("idle")
                }
                "StopFailure" => Some("failed"),
                _ => None,
            }
        }
        "codex" | "antigravity" => match event {
            "SessionStart" | "Interrupt" | "Stop" => Some("idle"),
            "UserPromptSubmit" | "PostToolUse" | "StopContinued" => Some("working"),
            "PermissionRequest" if self_reviewed(e) => Some("working"),
            "PermissionRequest" if field("tool_name")?.as_deref() == Some("AskUserQuestion") => {
                Some("waiting-question")
            }
            "PermissionRequest" => Some("waiting-permission"),
            "SessionEnd" => Some("done"),
            _ => None,
        },
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn half_an_emoji_in_one_event_hides_no_other() {
        let dir = std::env::temp_dir().join(format!("mesa-events-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = concat!(
            r#"{"event":"PostToolUse","at":"2026-01-01T00:00:00Z","payload":{"tool_response":"cut \ud83d"}}"#,
            "\n",
            r#"{"event":"Stop","at":"2026-01-01T00:00:01Z"}"#,
            "\n"
        );
        std::fs::write(dir.join("ab12cd34.jsonl"), log).unwrap();
        let events = read(&dir, "ab12cd34").unwrap();
        assert_eq!(events.len(), 2);
        let has = |event| has(&dir, "ab12cd34", event).unwrap();
        assert!(has("Stop") && !has("UserPromptSubmit"));
        assert_eq!(
            events[0]["payload"]["tool_response"]
                .as_str()
                .map(|t| t.ends_with(char::REPLACEMENT_CHARACTER)),
            Some(true)
        );
        let (found, end) = scan(&dir, "ab12cd34", 0).unwrap();
        assert_eq!((found.len(), end), (2, log.len() as u64));
        std::fs::remove_dir_all(&dir).unwrap();
    }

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
    }
}
