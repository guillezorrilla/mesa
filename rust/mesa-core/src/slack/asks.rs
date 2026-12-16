//! What bots were asked from Slack: each ask is kept on the mention it came from (slack/mentions.rs),
//! as `ask`, with the bot, its state and why it failed.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::state;
use crate::slack::names::{channel, label};
use crate::slack::{mentions, settings};

/// Not typed yet: its bot's Home is busy.
pub(crate) const QUEUED: &str = "queued";
/// Typed into the Home, and not answered.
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

/// An ask as `mesa slack asks --json` gives it: never its words.
fn row(slack: &Value, bots: &[Value], mention: &Value) -> Value {
    let ask = &mention["ask"];
    let mut who = json!({"id": mention["user"]});
    if let Some(name) = mention.get("name") {
        who["name"] = name.clone();
    }
    let mut row = json!({
        "id": ask["id"],
        "mention": mention["id"],
        "at": mention["at"],
        "state": ask["state"],
        "bot": bot_name(bots, mention),
        "user": who,
        "channel": {"id": mention["channel"], "url": channel(slack, mention)},
        "thread": thread(mention),
    });
    for key in ["error", "slackError", "sentAt", "answeredAt", "session"] {
        if let Some(value) = ask.get(key) {
            row[key] = value.clone();
        }
    }
    row
}

/// The `ts` of the thread `mention` is in, or starts.
pub(crate) fn thread(mention: &Value) -> &Value {
    mention.get("threadTs").unwrap_or(&mention["ts"])
}

/// `mesa slack asks` with no state: every ask, newest first.
pub(crate) fn list(call: &Call) -> Result<ExitCode, Failure> {
    let slack = settings::read(call)?.ok_or_else(settings::not_connected)?;
    let bots = crate::bots::store::list(call)?;
    let asks = all(&mentions::file(call));
    let rows: Vec<Value> = asks.iter().rev().map(|m| row(&slack, &bots, m)).collect();
    let text = |v: &Value| v.as_str().unwrap_or("-").to_owned();
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let who = label(r["user"]["name"].as_str(), &text(&r["user"]["id"]));
            let state = match r["error"].as_str() {
                Some(error) => format!("{} ({error})", text(&r["state"])),
                None => text(&r["state"]),
            };
            vec![text(&r["id"]), text(&r["at"]), text(&r["bot"]), state, who]
        })
        .collect();
    let cells: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let said = match rows.is_empty() {
        true => "no asks from Slack yet".to_owned(),
        false => crate::cli::columns::columns(&cells).join("\n"),
    };
    Ok(say_data(call.json, &json!(rows), &said))
}
