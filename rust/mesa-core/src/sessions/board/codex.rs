//! Where a Codex session is once its last hook no longer says (ADR-0003, 2026-12-15): no hook fires
//! when a person allows a prompt or a turn ends in an error, and one can be missed or late.

use serde_json::Value;

use crate::agents::reading::codex_rollout::{self, Turn};
use crate::hooks::signals::{Event, hook_state};
use crate::sessions::board::faro::{LISTING_LAG_MS, PROCESS, TAIL, ms, waiting};

/// A state with its confidence and source.
pub type Reading = (&'static str, f64, &'static str);

/// What the rollout and the pane's `tail` say of session `r` in place of the state hook event `e`
/// gave; none while that stands, for another agent, and for a Structured session, whose pane is
/// Mesa's own.
pub fn moved_on(r: &Value, e: &Event, now_ms: i64, tail: Option<&str>) -> Option<Reading> {
    if r["agent"] != "codex" || r["view"] == "structured" {
        return None;
    }
    let state = hook_state("codex", e)??;
    if state == "done" {
        return None;
    }
    let turn = codex_rollout::file(&e["payload"]).and_then(|f| codex_rollout::turn(&f));
    let screen = tail.and_then(|t| crate::agents::reading::screen::state("codex", t));
    let settled = (now_ms - ms(e["at"].as_str()?)?) as f64 > LISTING_LAG_MS;
    read(state, e, settled, turn.as_ref(), screen).filter(|(now, ..)| *now != state)
}

fn read(
    state: &str,
    e: &Event,
    settled: bool,
    turn: Option<&Turn>,
    screen: Option<&'static str>,
) -> Option<Reading> {
    let Some(turn) = turn else {
        // A wait a person just answered shows work at once; else the pane may trail the hook.
        let answered = waiting(state) && screen == Some("working");
        return screen
            .filter(|_| settled || answered)
            .map(|s| (s, TAIL, "tmux"));
    };
    let own = e["payload"]["turn_id"].as_str() == Some(turn.id.as_str());
    let newer = ms(&turn.at)? > ms(e["at"].as_str()?)?;
    if !turn.going {
        return (own || newer).then_some(("idle", PROCESS, "listing"));
    }
    // A turn's end reaches the rollout just after its Stop; past that, the turn went on.
    if state == "idle" && !newer && !(own && settled) {
        return None;
    }
    match screen {
        Some("waiting-permission") => Some(("waiting-permission", TAIL, "tmux")),
        _ if state == "idle" => Some(("working", PROCESS, "listing")),
        // The dialog stands in the composer's place: with the composer back, nobody is asked.
        Some("working" | "idle") if waiting(state) => Some(("working", TAIL, "tmux")),
        _ => None,
    }
}
