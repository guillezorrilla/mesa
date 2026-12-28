//! The mentions heard from Slack, in the profile's `slack.json`, each with what became of it. A
//! mention's text is there only until it is refused, or typed into its thread's session.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::shared::state;

/// How long a settled mention is kept, so that its event counts once however late Slack sends it
/// again: an app's Delayed Events go on for a day.
const KEPT_MS: i64 = 7 * 24 * 60 * 60 * 1000;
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
    ] {
        if let Some(value) = id(value) {
            mention[key] = json!(value);
        }
    }
    // Whatever it says: no person's message has one.
    if let Some(bot) = event.get("bot_id") {
        mention["bot"] = id(bot).map_or(json!(true), |bot| json!(bot));
    }
    Some(mention)
}

/// The `ts` of the thread `mention` is in, or starts.
pub(crate) fn thread(mention: &Value) -> &Value {
    mention.get("threadTs").unwrap_or(&mention["ts"])
}

/// The link to the channel of `mention` in the connected workspace: a channel's name needs a scope
/// Mesa does not ask for.
pub(crate) fn channel(slack: &Value, mention: &Value) -> String {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    format!(
        "{}archives/{}",
        text(&slack["url"]),
        text(&mention["channel"])
    )
}

fn list(all: &mut Map<String, Value>) -> Option<&mut Vec<Value>> {
    let held = all.entry("mentions").or_insert_with(|| json!([]));
    held.as_array_mut()
}

/// The first mention that `is` the one.
fn find(
    all: &mut Map<String, Value>,
    is: impl Fn(&Value) -> bool,
) -> Option<&mut Map<String, Value>> {
    list(all)?.iter_mut().find(|m| is(m))?.as_object_mut()
}

/// `mention` kept: false when its event was heard before, none when it could not be saved.
pub(crate) fn save(file: &Path, mention: Value) -> Option<bool> {
    state::change_object(file, |all| {
        let held = list(all)?;
        if held.iter().any(|m| m["id"] == mention["id"]) {
            return Some(false);
        }
        held.push(mention);
        let since = state::iso(state::now_ms() - KEPT_MS);
        held.retain(|m| m.get("text").is_some() || m["at"].as_str() >= Some(&since));
        Some(true)
    })
}

/// The first mention that `is` the one, changed by `change`: what that gives, none when no mention is or
/// it could not be saved.
pub(crate) fn edit<T>(
    file: &Path,
    is: impl Fn(&Value) -> bool,
    change: impl FnOnce(&mut Map<String, Value>) -> T,
) -> Option<T> {
    state::change_object(file, |all| Some(change(find(all, is)?)))
}

fn read(file: &Path) -> Value {
    state::read_json(file).flatten().unwrap_or_default()
}

/// Every mention kept, oldest first.
pub(crate) fn all(file: &Path) -> Vec<Value> {
    read(file)["mentions"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The mentions not seen to yet, oldest first: neither refused nor made an ask.
pub(crate) fn waiting(file: &Path) -> Vec<Value> {
    let mut held = all(file);
    held.retain(|m| m.get("text").is_some() && m.get("ask").is_none());
    held
}

/// What was `decided` of the mention `id` kept with it; the text of one not accepted goes, and a
/// refusal nobody was told of is counted.
pub(crate) fn decide(file: &Path, id: &str, decided: &Value) -> Option<()> {
    state::change_object(file, |all| {
        let mention = find(all, |m| m["id"] == id)?;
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
    read(file)[UNTOLD].as_u64().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_counts_once_for_a_week() {
        let dir = std::env::temp_dir().join(format!("mesa-mentions-{}", std::process::id()));
        let file = dir.join("slack.json");
        let heard = |id: &str, hours: i64| {
            let at = state::iso(state::now_ms() - hours * 60 * 60 * 1000);
            save(&file, json!({"id": id, "at": at})).unwrap()
        };
        assert!(heard("EvOld", 8 * 24));
        assert!(heard("EvDay", 49));
        assert!(!heard("EvDay", 0));
        let ids: Vec<Value> = all(&file).iter().map(|m| m["id"].clone()).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ids, ["EvDay"]);
    }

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
