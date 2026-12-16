//! What a Claude Code session's transcript says over its last hook: an interrupted turn fires no
//! Stop, so the hook before it would read working until the listing is trusted over it.

use serde_json::Value;

use crate::hooks::signals::{Event, hook_state};
use crate::sessions::board::codex::Reading;
use crate::sessions::board::faro::{PROCESS, ms, waiting};
use crate::sessions::native::history::last_matching_line;

/// Holds the lines Claude Code writes after an interrupted turn.
const INTERRUPT_TAIL: u64 = 64 << 10;

/// Idle, when the turn hook event `e` speaks of was interrupted since; none while `e` stands.
pub fn interrupted(r: &Value, e: &Event) -> Option<Reading> {
    if r["agent"] != "claude" {
        return None;
    }
    let state = hook_state("claude", e)??;
    if state != "working" && !waiting(state) {
        return None;
    }
    let file = crate::usage::readers::transcript("claude", e["payload"]["session_id"].as_str()?)??;
    let at = last_matching_line(&file, Some(INTERRUPT_TAIL), |line| {
        let entry = serde_json::from_str::<Value>(line).unwrap_or_default();
        Some(
            (matches!(entry["type"].as_str(), Some("user" | "assistant"))
                && entry["isSidechain"] != true)
                .then(|| interrupt_at(&entry)),
        )
    })
    .ok()????;
    (ms(&at)? >= ms(e["at"].as_str()?)?).then_some(("idle", PROCESS, "listing"))
}

/// When `entry` says the person interrupted the turn, as Claude Code writes it.
fn interrupt_at(entry: &Value) -> Option<String> {
    entry["message"]["content"][0]["text"]
        .as_str()
        .filter(|t| t.starts_with("[Request interrupted by user"))?;
    Some(entry["timestamp"].as_str()?.to_owned())
}
