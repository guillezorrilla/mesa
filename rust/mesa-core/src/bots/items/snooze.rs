//! A finding the person put aside for some days: it stays open, and comes back by itself.

use serde_json::{Value, json};

use super::recheck::{is_open_finding, open_finding};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::{iso, now_ms};

const DAY_MS: i64 = 24 * 60 * 60_000;
const MOST_DAYS: i64 = 90;

/// `mesa bots items snooze`.
pub(super) fn set(item: &mut Value, call: &Call) -> Result<(), Failure> {
    open_finding(item)?;
    let days = call.values.value("days");
    if call.values.given("off") == days.is_some() {
        return Err(Failure::usage("say --days <n> or --off"));
    }
    let Some(days) = days else {
        if let Some(item) = item.as_object_mut() {
            item.shift_remove("snoozedUntil");
        }
        return Ok(());
    };
    let days = days.parse().ok().filter(|n| (1..=MOST_DAYS).contains(n));
    let days: i64 = days.ok_or_else(|| Failure::usage(format!("--days is 1 to {MOST_DAYS}")))?;
    item["snoozedUntil"] = json!(iso(now_ms() + days * DAY_MS));
    Ok(())
}

/// Until when the open finding `item` is put aside; none once that passed.
pub(super) fn until(item: &Value) -> Option<&str> {
    let until = item["snoozedUntil"].as_str()?;
    (is_open_finding(item) && iso_ms(until)? > now_ms()).then_some(until)
}
