//! Whether a session's conversation was asked something from Slack, whose words never reach the
//! vault (ADR-0040). One such ask keeps all of it out: a later turn or the summary of a compacted
//! conversation may say the words again, and nothing marks them there.

use std::path::Path;

use serde_json::{Map, Value};

use crate::shared::text::untrusted::SLACK_FENCE;

type Record = Map<String, Value>;

/// Whether Slack's words were typed into `s`, or into a session it carries on; `None` when one of
/// them does not read.
pub(crate) fn asked(dir: &Path, home: &str, s: &Record) -> Option<bool> {
    asked_before(dir, home, s, None, &mut Default::default())
}

pub(crate) fn asked_before(
    dir: &Path,
    home: &str,
    s: &Record,
    deadline: Option<std::time::Instant>,
    paths: &mut crate::sessions::native::conversation_search::Transcripts,
) -> Option<bool> {
    use std::io::{BufRead, BufReader};
    // Impact must establish exclusion over the whole conversation, even if only the tail is displayed.
    let mut remaining = 16_u64 << 20;
    let mut seen: Vec<String> = Vec::new();
    let mut native = std::collections::HashSet::new();
    let mut at = Some(s.clone());
    while let Some(r) = at {
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            return None;
        }
        let text = |key: &str| r.get(key).and_then(Value::as_str);
        let id = text("id")?.to_owned();
        if seen.contains(&id) {
            return if deadline.is_some() {
                None
            } else {
                Some(false)
            };
        }

        let file = match (text("agent"), text("agentSessionId")) {
            (Some(agent), Some(conversation)) => {
                if native.insert((agent.to_owned(), conversation.to_owned())) {
                    let path = paths.resolve(home, agent, conversation, deadline)?;
                    if deadline.is_some() && path.is_none() {
                        return None;
                    }
                    path
                } else {
                    None
                }
            }
            _ if deadline.is_some() => return None,
            _ => None,
        };
        if let Some(file) = file {
            let file = std::fs::File::open(file).ok()?;
            if deadline.is_some() {
                remaining = remaining.checked_sub(file.metadata().ok()?.len())?;
            }
            let mut reader = BufReader::new(file);
            let mut line = Vec::new();
            let mut verified = false;
            loop {
                if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
                    return None;
                }
                line.clear();
                if reader.read_until(b'\n', &mut line).ok()? == 0 {
                    break;
                }
                if deadline.is_some() {
                    let entry: Value = serde_json::from_slice(&line).ok()?;
                    let kind = entry.get("type")?.as_str()?;
                    let message = entry.get("payload").unwrap_or(&entry["message"]);
                    if kind == "user" && message["role"] != "user"
                        || message["role"] == "user"
                            && !matches!(&message["content"], Value::Array(_) | Value::String(_))
                        || message["type"] == "user_message" && !message["message"].is_string()
                        || message["type"] == "message" && !message["role"].is_string()
                    {
                        return None;
                    }
                    verified = true;
                    if slack_prompt(&entry) {
                        return Some(true);
                    }
                } else if typed(&String::from_utf8_lossy(&line)) {
                    return Some(true);
                }
            }
            if deadline.is_some() && !verified {
                return None;
            }
        }
        seen.push(id);
        // A terminal fork has no native parent ID. A worker has its own brief or Task,
        // and handoffs and resumes have explicit history below.
        if deadline.is_some()
            && r.contains_key("parent")
            && !r.contains_key("forkOf")
            && !r.contains_key("handoffFrom")
            && !r.contains_key("resumedFrom")
            && !r.contains_key("after")
            && !r.contains_key("task")
            && r.get("brief") != Some(&Value::Bool(true))
        {
            return None;
        }
        if deadline.is_some() && r.contains_key("forkOf") {
            // The inherited part of a fork may only exist in its parent's transcript.
            let parent = crate::sessions::native::chat::fork_parent(dir, &r)?;
            if parent.get("agent") != r.get("agent")
                || parent.contains_key("bot")
                || parent.contains_key("fromShare")
                || parent
                    .get("permissionMode")
                    .is_some_and(|mode| mode == crate::agents::permission_modes::SHARED)
            {
                return None;
            }
            at = Some(parent);
            continue;
        }
        at = match text("handoffFrom").or(text("resumedFrom")) {
            Some(from) => {
                let previous = crate::sessions::record::store::find(dir, from)?.ok()?;
                if deadline.is_some() && previous.is_none() {
                    return None;
                }
                previous
            }
            None => None,
        };
    }
    Some(false)
}

/// Whether the transcript's `line` is a prompt with Slack's words, and not a file or a command's
/// output that names their fence.
fn typed(line: &str) -> bool {
    if !line.contains(SLACK_FENCE) {
        return false;
    }
    let entry: Value = serde_json::from_str(line).unwrap_or_default();
    slack_prompt(&entry)
}

fn slack_prompt(entry: &Value) -> bool {
    fn fenced(value: &Value) -> bool {
        match value {
            Value::String(s) => s.contains(SLACK_FENCE),
            Value::Array(a) => a.iter().any(fenced),
            Value::Object(m) => m.values().any(fenced),
            _ => false,
        }
    }
    // Antigravity's user input: typed there, or sent there through Mesa's hook (SYSTEM_SDK).
    if entry["type"] == "USER_INPUT"
        || entry["source"] == "USER_EXPLICIT"
        || entry["attachment"]["type"] == "queued_command"
    {
        return fenced(entry);
    }
    let message = entry.get("payload").unwrap_or(&entry["message"]);
    if message["type"] == "user_message" {
        return fenced(&message["message"]);
    }
    message["role"] == "user"
        && match message["content"].as_array() {
            Some(blocks) => blocks
                .iter()
                .any(|block| block["type"] != "tool_result" && fenced(block)),
            None => fenced(&message["content"]),
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_prompt_counts() {
        let words = format!("```{SLACK_FENCE}\nwhich tide?\n```");
        let is = |entry: Value| typed(&entry.to_string());
        let said = |role: &str, content: Value| json!({"role": role, "content": content});
        assert!(is(
            json!({"type": "user", "message": said("user", json!(words))})
        ));
        let parts = json!([{"type": "input_text", "text": words}]);
        assert!(is(
            json!({"type": "response_item", "payload": said("user", parts)})
        ));
        assert!(is(
            json!({"source": "USER_EXPLICIT", "type": "USER_INPUT", "content": words})
        ));
        assert!(is(
            json!({"source": "SYSTEM_SDK", "type": "USER_INPUT", "content": words})
        ));
        assert!(!is(
            json!({"source": "MODEL", "type": "GENERIC", "content": words})
        ));
        let queued = json!({"type": "queued_command", "prompt": words});
        assert!(is(json!({"type": "attachment", "attachment": queued})));
        let result = json!([{"type": "tool_result", "content": words}]);
        assert!(!is(
            json!({"type": "user", "message": said("user", result)})
        ));
        assert!(!is(
            json!({"type": "assistant", "message": said("assistant", json!(words))})
        ));
        assert!(!is(
            json!({"type": "user", "message": said("user", json!("which tide?"))})
        ));
    }
}
