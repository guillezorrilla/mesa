//! The brake on bots that ask each other: past a few asks of one bot on one ticket or pull request
//! as the person, the next ones wait for their yes. It needs nothing of the agent, whose mark
//! (mark.rs) may be missing.

use serde_json::Value;

use crate::notifications::items::{automation_item, of_bot};
use crate::notifications::muted::NEEDS_YOU;
use crate::shared::formats::schema::iso_ms;

const MOST: usize = 3;
const MINUTES: i64 = 10;

/// The ticket or pull request of the ask `trigger`.
fn item(trigger: &Value) -> &str {
    let text = |key: &str| trigger[key].as_str();
    text("ticket").or(text("prUrl")).unwrap_or_default()
}

/// Whether `run` is a held ask that still waits.
pub(crate) fn waits(run: &Value) -> bool {
    run["status"] == "pending" && run["trigger"].get("held").is_some()
}

/// Since when the asks of `rule`'s bot are held where `trigger` asks it, when this one is too: the
/// `runs` have its most of the last minutes already. One the person let through counts.
pub(crate) fn held(runs: &[Value], rule: &Value, trigger: &Value) -> Option<Value> {
    let said = |t: &Value| iso_ms(t["said"].as_str()?);
    let at = said(trigger).filter(|_| trigger["trusted"] == true)?;
    let here = |run: &&Value| {
        let t = &run["trigger"];
        run["rule"]["bot"] == rule["bot"] && t["trusted"] == true && item(t) == item(trigger)
    };
    let near = |run: &&Value| {
        said(&run["trigger"]).is_some_and(|then| (at - then).abs() < MINUTES * 60_000)
    };
    let sent = |run: &&Value| !waits(run) && run["status"] != "cancelled" && near(run);
    if runs.iter().filter(here).filter(sent).count() < MOST {
        return None;
    }
    let waiting = runs.iter().filter(here).find(|r| waits(r));
    Some(
        waiting
            .map_or(&trigger["at"], |r| &r["trigger"]["held"])
            .clone(),
    )
}

/// Why a held ask of `bot` waits.
pub(crate) fn reason(bot: &str) -> String {
    format!(
        "{bot} was asked here {MOST} times in {MINUTES} minutes as you. It may be bots answering each other, so this one waits for your yes."
    )
}

/// One item for each ticket or pull request where `runs` has held asks of a bot.
pub(crate) fn items(runs: &[Value]) -> Vec<Value> {
    let mut items: Vec<Value> = Vec::new();
    for run in runs.iter().filter(|r| waits(r)) {
        let (bot, trigger) = (
            run["rule"]["bot"].as_str().unwrap_or_default(),
            &run["trigger"],
        );
        let on = item(trigger);
        let since = trigger["held"].as_str().unwrap_or_default();
        let fingerprint = format!("held:{bot}:{on}:{since}");
        if items
            .iter()
            .any(|i| i["fingerprint"] == fingerprint.as_str())
        {
            continue;
        }
        let item = automation_item(
            &since.into(),
            format!("New asks of {bot} on {on} wait for you"),
            format!(
                "{} Approve it in Automations to send it, or cancel it.",
                reason(bot)
            )
            .into(),
            fingerprint,
            "automations",
        );
        items.push(of_bot(item, &run["rule"]["bot"], NEEDS_YOU));
    }
    items
}
