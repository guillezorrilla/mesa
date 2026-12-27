//! The asks whose bot ended its turn and wrote no answer: each fails, and its thread is told once.

use std::path::Path;

use serde_json::Value;

use crate::bots::crew::{self, Crew};
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::input::send::waiting;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::now_ms;
use crate::slack::asks;
use crate::slack::posting::reply;
use crate::slack::posting::tell::tell;

/// How long a Home that ended a turn must stay so: a prompt it had queued starts the next at once.
const SETTLED_MS: i64 = 5_000;
/// How long a Home may show no turn at all after an ask was typed.
const NO_TURN_MS: i64 = 60_000;

/// Fails each sent ask whose turn is over: whether any is left to look at.
pub(crate) fn look(call: &Call, file: &Path) -> Result<bool, Failure> {
    let open = asks::in_state(file, &[asks::SENT]);
    if open.is_empty() {
        return Ok(false);
    }
    let rows = crew::board(call)?;
    let crew = Crew::load(call)?;
    let bots = store::list(call)?;
    for mention in &open {
        let ask = &mention["ask"];
        let home = match ask["session"].as_str() {
            Some(id) => Some(crew.heir(id)),
            // The listener died as it typed it.
            None => asks::bot_name(&bots, mention)
                .and_then(|bot| crew.home(&bot))
                .and_then(|home| home["id"].as_str()),
        };
        let row = home.and_then(|id| rows.iter().find(|r| r["id"] == id));
        let sent = ask["sentAt"].as_str().and_then(iso_ms).unwrap_or_default();
        let id = ask["id"].as_str().unwrap_or_default();
        if over(row, sent, now_ms()) && mark_unanswered(file, id) {
            tell(call, file, id, |_, _, owner| {
                format!("No answer was written. Ask again or ask {}.", owner())
            });
        }
    }
    Ok(true)
}

fn mark_unanswered(file: &Path, id: &str) -> bool {
    // A reply stays sent through every part and retry. Check again on the next listener tick.
    let Some(_lock) = reply::lock_ask(file, id, 0) else {
        return false;
    };
    asks::fail(file, id, &[asks::SENT], "no-answer") == Some(true)
}

/// Whether the turn of what was typed at `sent` into the Home of `row` is over.
fn over(row: Option<&Value>, sent: i64, now: i64) -> bool {
    let Some(row) = row else {
        return true;
    };
    if row["lastState"]["state"] == "working" || waiting(row) {
        return false;
    }
    let since = row["lastState"]["at"].as_str().and_then(iso_ms);
    match since.filter(|since| *since > sent) {
        Some(since) => now - since >= SETTLED_MS,
        None => now - sent >= NO_TURN_MS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_turn_is_over_once_its_home_settles_idle() {
        let at = |s: i64| crate::shared::state::iso(1_765_800_000_000 + s * 1000);
        let ms = |s: i64| 1_765_800_000_000 + s * 1000;
        let row = |state: &str, s: i64| json!({"lastState": {"state": state, "at": at(s)}});
        let of = |row: Value, now: i64| over(Some(&row), ms(10), ms(now));
        assert!(!of(row("working", 11), 600));
        assert!(!of(row("waiting-permission", 12), 600));
        assert!(!of(row("idle", 20), 22) && of(row("idle", 20), 25));
        // Idle since before it was typed: its turn may not have shown yet.
        assert!(!of(row("idle", 5), 40) && of(row("idle", 5), 70));
        assert!(of(row("failed", 20), 25));
        assert!(over(None, ms(10), ms(11)));
    }
}
