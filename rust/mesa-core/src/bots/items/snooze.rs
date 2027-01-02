//! An open item the person put aside for some days: it comes back by itself, and at once when its bot
//! asks something (tasks/activity.rs ends the snooze then).

use serde_json::{Value, json};

use super::{label, stale};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::{iso, now_iso, now_ms};
use crate::tasks::file::is_closed;

const DAY_MS: i64 = 24 * 60 * 60_000;
const MOST_DAYS: i64 = 90;

/// `mesa bots items snooze`.
pub(super) fn set(item: &mut Value, call: &Call) -> Result<(), Failure> {
    let days = call.values.value("days");
    if call.values.given("off") == days.is_some() {
        return Err(Failure::usage("say --days <n> or --off"));
    }
    if is_closed(item) {
        return Err(Failure::usage(format!(
            "{} is closed; only an open item is snoozed",
            label(item)
        )));
    }
    let Some(days) = days else {
        if item.get("snoozedUntil").is_some() {
            end(item);
            stale::touch(item);
        }
        return Ok(());
    };
    let days = days.parse().ok().filter(|n| (1..=MOST_DAYS).contains(n));
    let days: i64 = days.ok_or_else(|| Failure::usage(format!("--days is 1 to {MOST_DAYS}")))?;
    item["snoozedUntil"] = json!(iso(now_ms() + days * DAY_MS));
    item["snoozedAt"] = json!(now_iso());
    Ok(())
}

pub(crate) fn end(item: &mut Value) {
    if let Some(item) = item.as_object_mut() {
        item.shift_remove("snoozedUntil");
        item.shift_remove("snoozedAt");
    }
}

/// Whether `question`, one its worker asked, came after the person put `item` aside. A private
/// worker's is in no activity, so it does not end the snooze there.
pub(super) fn asked_since(item: &Value, question: &Value) -> bool {
    let ms = |at: &Value| at.as_str().and_then(iso_ms);
    ms(&question["at"]) > ms(&item["snoozedAt"])
}

/// Until when the open `item` is put aside; none once that passed.
pub(super) fn until(item: &Value) -> Option<&str> {
    let until = item["snoozedUntil"].as_str()?;
    (!is_closed(item) && iso_ms(until)? > now_ms()).then_some(until)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_question_asked_later_counts() {
        let item = json!({"snoozedAt": "2026-12-20T10:00:00.000Z"});
        let at = |at: &str| asked_since(&item, &json!({"at": at}));
        assert!(at("2026-12-21T10:00:00.000Z") && !at("2026-12-19T10:00:00.000Z"));
    }
}
