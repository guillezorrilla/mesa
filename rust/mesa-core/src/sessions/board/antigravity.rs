//! Where an Antigravity session in Terminal view is once its last hook no longer says: none fires as
//! it asks for a permission, nor when a turn is denied or interrupted, so its pane does.

use serde_json::Value;

use crate::hooks::signals::{Event, hook_state};
use crate::sessions::board::codex::Reading;
use crate::sessions::board::faro::{LISTING_LAG_MS, TAIL, ms, waiting};

/// What the pane's `tail` shows of session `r` in place of the state hook event `e` gave; none while
/// that stands, and for a Structured session, whose pane is Mesa's own.
pub fn moved_on(r: &Value, e: &Event, now_ms: i64, tail: Option<&str>) -> Option<Reading> {
    if r["agent"] != "antigravity" || r["view"] == "structured" {
        return None;
    }
    let state = hook_state("antigravity", e)??;
    let shown = crate::agents::reading::screen::state("antigravity", tail?)?;
    // The pane may trail the hook, but a dialog in it is there now.
    let settled = (now_ms - ms(e["at"].as_str()?)?) as f64 > LISTING_LAG_MS;
    (shown != state && (settled || waiting(shown))).then_some((shown, TAIL, "tmux"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn its_pane_says_what_no_hook_does() {
        let r = json!({"agent": "antigravity"});
        let e = json!({"event": "PostToolUse", "at": "2026-12-01T10:00:00.000Z", "payload": {}});
        let at = ms("2026-12-01T10:00:00.000Z").unwrap();
        let read = |now, tail| moved_on(&r, &e, now, Some(tail)).map(|(state, ..)| state);
        let asks = "Requesting permission for:\n  ls\nesc to cancel";
        assert_eq!(read(at, asks), Some("waiting-permission"));
        assert_eq!(read(at, "? for shortcuts"), None);
        assert_eq!(read(at + 60_000, "? for shortcuts"), Some("idle"));
        assert_eq!(read(at + 60_000, "esc to cancel"), None);
    }
}
