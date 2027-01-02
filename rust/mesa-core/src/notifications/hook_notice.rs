//! notifications/inbox-items.ts `hookItem`: the notice one of a session's hook events raises, if
//! any, which the Inbox keeps and a child report reads.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// What the Inbox calls a worktree whose Setup failed; muted.rs tells it by this.
pub(crate) const SETUP_TITLE: &str = "Worktree setup failed";

/// agents/hooks.ts `SETUP_FAILED`.
const SETUP_FAILED: &str = "SetupFailed";

/// The first 20 hex digits of `text`'s SHA-256.
pub fn hash20(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()[..20]
        .to_owned()
}

/// `hookItem(session, event)`: `Some(None)` for no notice; `None` for a time this port does not
/// read as Date.parse does.
pub fn hook_item(session: &str, e: &Map<String, Value>) -> Option<Option<Value>> {
    let at = e.get("at")?.as_str()?;
    // inbox-items.ts: an event whose time does not parse is no notice.
    if crate::logs::cloud::since::date_parse(at).is_none() {
        return Some(None);
    }
    let empty = Map::new();
    let payload = match e.get("payload") {
        Some(Value::Object(p)) => p,
        _ => &empty,
    };
    let event = e.get("event").and_then(Value::as_str).unwrap_or_default();
    let child = !crate::hooks::events::parent(e);
    let question = payload.get("tool_name") == Some(&json!("AskUserQuestion"));
    let setup_failed = event == SETUP_FAILED;
    if crate::hooks::events::self_reviewed(e) {
        return Some(None);
    }
    let kind =
        if setup_failed || event == "PermissionRequest" || (event == "PreToolUse" && question) {
            if child { "subagent" } else { "input-required" }
        } else if event == "Stop" && !child {
            "finished"
        } else {
            return Some(None);
        };
    let title = match kind {
        _ if setup_failed => SETUP_TITLE,
        "input-required" if question => "Question needs an answer",
        "input-required" => "Session needs permission",
        "finished" => "Session turn finished",
        _ => "Subagent needs permission",
    };
    let field = |k: &str| {
        payload
            .get(k)
            .map(crate::shared::formats::js_json::as_js)
            .unwrap_or(Value::Null)
    };
    let mut parts = vec![
        json!(session),
        json!(kind),
        field("agent_id"),
        field("tool_name"),
        field("tool_input"),
    ];
    if setup_failed {
        parts.push(json!(SETUP_FAILED));
    }
    let fingerprint = hash20(&crate::shared::formats::js_json::compact(&Value::Array(
        parts,
    )));
    Some(Some(json!({
        "session": session,
        "at": at,
        "kind": kind,
        "title": title,
        "fingerprint": fingerprint,
        "target": {"kind": "session", "id": session},
    })))
}
