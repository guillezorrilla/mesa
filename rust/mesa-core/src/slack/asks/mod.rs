//! What bots were asked from Slack: each ask is kept on the mention it came from (slack/mentions.rs),
//! as `ask`, with the bot, its state and why it failed.

pub mod check;
pub mod deliver;
pub mod hand;
pub mod list;
pub mod prompt;
pub mod refusal;
pub mod threads;
pub mod unanswered;

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::shared::state;
use crate::slack::mentions;

/// Not typed yet: its thread's session is busy, or there is no place for one.
pub(crate) const QUEUED: &str = "queued";
/// Typed into its thread's session, and not answered.
pub(crate) const SENT: &str = "sent";
pub(crate) const ANSWERED: &str = "answered";
pub(crate) const FAILED: &str = "failed";

/// The mention `id` is an ask of `bot` from now on, none when it names none: its new id.
pub(crate) fn open(file: &Path, id: &str, bot: Option<&Value>) -> Option<String> {
    let ask = state::uuid()?.chars().take(8).collect::<String>();
    let mut kept = json!({"id": ask, "state": QUEUED});
    if let Some(bot) = bot {
        kept["bot"] = json!({"id": bot["id"], "name": bot["name"]});
    }
    mentions::edit(file, |m| m["id"] == id, |m| m.insert("ask".into(), kept))?;
    Some(ask)
}

/// The ask `id` changed by `change`, when it is in one of the states `from`: whether it was.
pub(crate) fn change(
    file: &Path,
    id: &str,
    from: &[&str],
    change: impl FnOnce(&mut Map<String, Value>),
) -> Option<bool> {
    let one = |m: &Value| m["ask"]["id"] == id;
    mentions::edit(file, one, |mention| {
        let Some(ask) = mention.get_mut("ask").and_then(Value::as_object_mut) else {
            return false;
        };
        if !from.iter().any(|state| ask["state"] == *state) {
            return false;
        }
        change(ask);
        // What is no longer waiting to be typed is kept without its words.
        if ask["state"] != QUEUED {
            mention.shift_remove("text");
        }
        true
    })
}

/// The ask `id` failed for `why`, when it was in one of the states `from`: whether it was.
pub(crate) fn fail(file: &Path, id: &str, from: &[&str], why: &str) -> Option<bool> {
    change(file, id, from, |ask| {
        ask.insert("state".into(), json!(FAILED));
        ask.insert("error".into(), json!(why));
    })
}

/// What Slack said no to for the ask `id`, kept beside its state.
pub(crate) fn note(file: &Path, id: &str, code: &str) {
    let any = [QUEUED, SENT, ANSWERED, FAILED];
    let _ = change(file, id, &any, |ask| {
        ask.insert("slackError".into(), json!(code));
    });
}

/// Every mention that became an ask, oldest first.
pub(crate) fn all(file: &Path) -> Vec<Value> {
    let mut asks = mentions::all(file);
    asks.retain(|m| m.get("ask").is_some());
    asks
}

/// The mentions whose ask is in one of `states`, oldest first.
pub(crate) fn in_state(file: &Path, states: &[&str]) -> Vec<Value> {
    let mut asks = all(file);
    asks.retain(|m| states.iter().any(|state| m["ask"]["state"] == *state));
    asks
}

/// The mention whose ask is `id`.
pub(crate) fn find(file: &Path, id: &str) -> Option<Value> {
    all(file).into_iter().find(|m| m["ask"]["id"] == id)
}

/// What the bot of `mention`'s ask is called now, or was when it is gone.
pub(crate) fn bot_name(bots: &[Value], mention: &Value) -> Option<String> {
    let asked = mention["ask"].get("bot")?;
    let bot = crate::bots::store::by_id(bots, &asked["id"]).unwrap_or(asked);
    bot["name"].as_str().map(str::to_owned)
}
