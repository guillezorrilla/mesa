//! The mentions heard from Slack, in the profile's `slack.json`. A mention's text is there only
//! while it waits to be handed on.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::shared::state;

/// How many settled mentions are kept. Slack sends one again for five minutes at most.
const KEPT: usize = 500;
const UNTOLD: &str = "refusedUntold";

pub(crate) fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("slack.json")
}

/// An id or a timestamp as Slack writes them: these go in links and commands.
fn id(value: &Value) -> Option<&str> {
    value.as_str().filter(|v| {
        (1..=60).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
    })
}

/// The mention in an Events API `payload`; none when it is another event, or no mention Slack
/// would send.
pub(crate) fn of(payload: &Value) -> Option<Value> {
    let event = &payload["event"];
    if event["type"] != "app_mention" {
        return None;
    }
    let mut mention = json!({
        "id": id(&payload["event_id"])?,
        "at": state::now_iso(),
        "channel": id(&event["channel"])?,
        "ts": id(&event["ts"])?,
        "text": event["text"].as_str()?,
    });
    for (key, value) in [
        ("team", &event["team"]),
        ("user", &event["user"]),
        ("threadTs", &event["thread_ts"]),
        ("bot", &event["bot_id"]),
    ] {
        if let Some(value) = id(value) {
            mention[key] = json!(value);
        }
    }
    Some(mention)
}

fn list(all: &mut Map<String, Value>) -> Option<&mut Vec<Value>> {
    let held = all.entry("mentions").or_insert_with(|| json!([]));
    held.as_array_mut()
}

/// `mention` kept: false when its event was heard before, none when it could not be saved.
pub(crate) fn save(file: &Path, mention: Value) -> Option<bool> {
    state::change_object(file, |all| {
        let held = list(all)?;
        if held.iter().any(|m| m["id"] == mention["id"]) {
            return Some(false);
        }
        held.push(mention);
        crate::shared::yaml_list::keep_newest(held, KEPT, |m| m.get("text").is_some());
        Some(true)
    })
}

/// Every mention kept, oldest first.
pub(crate) fn all(file: &Path) -> Vec<Value> {
    let all = state::read_json(file).flatten().unwrap_or_default();
    all["mentions"].as_array().cloned().unwrap_or_default()
}

/// The mentions that still hold their text, oldest first.
pub(crate) fn waiting(file: &Path) -> Vec<Value> {
    let mut held = all(file);
    held.retain(|m| m.get("text").is_some());
    held
}

/// What was `decided` of the mention `id` kept with it; the text of one not accepted goes, and a
/// refusal nobody was told of is counted.
pub(crate) fn decide(file: &Path, id: &str, decided: &Value) -> Option<()> {
    state::change_object(file, |all| {
        let mention = list(all)?.iter_mut().find(|m| m["id"] == id)?;
        let mention = mention.as_object_mut()?;
        mention.extend(decided.as_object()?.clone());
        if decided["decision"] != "accepted" {
            mention.shift_remove("text");
        }
        if decided["decision"] == "refused" && decided.get("told").is_none() {
            let untold = all.get(UNTOLD).and_then(Value::as_u64).unwrap_or(0);
            all.insert(UNTOLD.into(), json!(untold + 1));
        }
        Some(())
    })
}

/// How many refusals nobody was told of.
pub(crate) fn untold(file: &Path) -> u64 {
    let all = state::read_json(file).flatten().unwrap_or_default();
    all[UNTOLD].as_u64().unwrap_or(0)
}

/// The mention `id` is done with: its text goes.
pub(crate) fn settle(file: &Path, id: &str) -> Option<()> {
    strip(file, |m| m["id"] == id)
}

/// Every text still held goes.
pub(crate) fn forget(file: &Path) -> Option<()> {
    match file.exists() {
        true => strip(file, |_| true),
        false => Some(()),
    }
}

fn strip(file: &Path, which: impl Fn(&Value) -> bool) -> Option<()> {
    state::change_object(file, |all| {
        for mention in list(all)?.iter_mut().filter(|m| which(m)) {
            mention.as_object_mut()?.shift_remove("text");
        }
        Some(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mention_keeps_the_events_own_team_and_no_odd_id() {
        let mut payload = json!({"event_id": "Ev1", "team_id": "T0OTHER", "event": {
            "type": "app_mention", "team": "T0TIDE", "user": "U0OWNER", "channel": "C0COVE",
            "ts": "1.2", "text": "hi"}});
        let mention = of(&payload).unwrap();
        assert_eq!(mention["team"], "T0TIDE");
        assert!(mention.get("threadTs").is_none());
        payload["event"]["channel"] = json!("C0/../x");
        assert!(of(&payload).is_none());
        assert!(of(&json!({"event": {"type": "message"}})).is_none());
    }
}
