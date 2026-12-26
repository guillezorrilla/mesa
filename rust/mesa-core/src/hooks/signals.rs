//! What a session's hook events say beyond their states (hooks/events.rs reads the log and each
//! event's state): the event a state reads from (`stateEvent` in signals/state.ts), the main
//! agent's activity and open subagents (signals/activity.ts), its last reply (`lastReply` in
//! reports/reports.ts), and a Setup session's outcome (start/setup-session.ts). Events are the log's
//! lines as JSON objects.

use std::path::Path;

use serde_json::{Value, json};

pub type Event = Value;

/// `readHookEvents`, each event an object value.
pub fn read(dir: &Path, id: &str) -> Option<Vec<Event>> {
    Some(
        crate::hooks::events::read(dir, id)?
            .into_iter()
            .map(Value::Object)
            .collect(),
    )
}

fn name(e: &Event) -> &str {
    e["event"].as_str().unwrap_or_default()
}

/// A payload field that is a string with something in it (activity.ts's `field`).
fn text<'a>(e: &'a Event, key: &str) -> Option<&'a str> {
    e.get("payload")?
        .as_object()?
        .get(key)?
        .as_str()
        .filter(|s| !s.is_empty())
}

/// `parentHook`.
pub fn parent_hook(e: &Event) -> bool {
    e.as_object().is_some_and(crate::hooks::events::parent)
}

/// `hookState`: `Some(None)` for an event that says nothing, `None` for the original.
pub fn hook_state(agent: &str, e: &Event) -> Option<Option<&'static str>> {
    crate::hooks::events::state(agent, e.as_object()?)
}

/// `stateEvent`: the latest parent state hook; a Notification after a Stop reads as that Stop.
pub fn state_event<'a>(agent: &str, events: &'a [Event]) -> Option<Option<&'a Event>> {
    let mut states: Vec<&Event> = Vec::new();
    for e in events {
        if parent_hook(e) && hook_state(agent, e)?.is_some() {
            states.push(e);
        }
    }
    let n = states.len();
    if n >= 2 && name(states[n - 1]) == "Notification" && name(states[n - 2]) == "Stop" {
        return Some(Some(states[n - 2]));
    }
    Some(states.last().copied())
}

/// `activityKind`.
fn activity_kind(tool: &str) -> &'static str {
    match tool {
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" | "apply_patch" => "writing",
        "Read" | "Grep" | "Glob" | "LS" | "ToolSearch" => "reading",
        "WebSearch" | "WebFetch" => "searching",
        "Agent" | "Task" | "Workflow" => "delegating",
        _ => "running",
    }
}

/// `sessionActivity`.
pub fn activity(events: &[Event]) -> Option<Value> {
    for e in events.iter().rev() {
        if !parent_hook(e) {
            continue;
        }
        if name(e) == "UserPromptSubmit" {
            return Some(json!({"kind": "thinking", "at": e["at"]}));
        }
        if matches!(name(e), "PreToolUse" | "PostToolUse")
            && let Some(tool) = text(e, "tool_name")
        {
            return Some(json!({"kind": activity_kind(tool), "tool": tool, "at": e["at"]}));
        }
    }
    None
}

/// `openSubagents`.
pub fn subagents(events: &[Event]) -> Vec<Value> {
    let mut open: Vec<(String, Value)> = Vec::new();
    for e in events {
        if matches!(name(e), "SessionStart" | "SessionEnd") {
            open.clear();
        }
        let Some(id) = text(e, "agent_id") else {
            continue;
        };
        if name(e) == "SubagentStop" {
            open.retain(|(k, _)| k != id);
        }
        if name(e) != "SubagentStart" {
            continue;
        }
        let mut sub = json!({"id": id});
        if let Some(kind) = text(e, "agent_type") {
            sub["type"] = json!(kind);
        }
        sub["since"] = e["at"].clone();
        // A Map's set keeps a known key in its place.
        match open.iter_mut().find(|(k, _)| k == id) {
            Some(slot) => slot.1 = sub,
            None => open.push((id.to_owned(), sub)),
        }
    }
    open.into_iter().map(|(_, v)| v).collect()
}

/// `lastReply`: the newest parent Stop whose `last_assistant_message` says something.
pub fn last_reply(events: &[Event]) -> Option<Value> {
    events.iter().rev().find_map(|e| {
        if name(e) != "Stop" || !parent_hook(e) {
            return None;
        }
        let said = e
            .get("payload")?
            .as_object()?
            .get("last_assistant_message")?
            .as_str()?;
        (!crate::shared::formats::schema::js_trim(said).is_empty())
            .then(|| json!({"text": said, "at": e["at"]}))
    })
}

/// `setupState`: a Setup session's logged outcome.
pub fn setup_state(events: &[Event]) -> Option<(&'static str, Value)> {
    let outcome = events
        .iter()
        .rfind(|e| matches!(name(e), "SetupDone" | "SetupFailed"))?;
    let state = if name(outcome) == "SetupFailed" {
        "failed"
    } else {
        "done"
    };
    Some((state, outcome["at"].clone()))
}

/// Whether any event is `SetupFailed`.
pub fn setup_failed(events: &[Event]) -> bool {
    events.iter().any(|e| name(e) == "SetupFailed")
}

/// The `at` of each `UserPromptSubmit` (hasConversation's prompts).
pub fn prompted(events: &[Event]) -> bool {
    events.iter().any(|e| name(e) == "UserPromptSubmit")
}
