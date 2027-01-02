//! The bots as the phone has them: each one's Home, its chats, one of its items, its Schedule and its
//! memory, their groups, and what the person does there, a chat started, a question answered, a
//! comment, a pause, a post in a group. Each through the command that
//! does it, whose rules and refusals hold here too (`mesa bots`).

mod groups;
mod memory;
mod schedule;

use serde_json::{Value, json};

use super::once::once;
use super::{command, run, stopped};
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::phone::serve::rows::Kept;
use crate::shared::formats::schema::iso_ms;

/// The newest of a bot's chats, and of what happened to an item, that are sent: a message to the phone
/// holds 600 KB.
const CHATS: usize = 30;
const ENTRIES: usize = 50;

/// The `bots` call. `acts` tells the phone that this Mac takes the calls below, and `groups` that it
/// takes those of a Schedule, a memory and a group: one that does not know a call never answers it.
pub(super) fn list(call: &Call, kept: &Kept) -> Result<Value, String> {
    let bots = store::list(call).map_err(|e| e.message)?;
    if bots.is_empty() {
        return Ok(json!({"bots": [], "acts": true, "groups": []}));
    }
    let board = kept.board(call)?;
    let homes =
        crate::bots::items::view::home::list(call, &bots, board.clone()).map_err(|e| e.message)?;
    let groups = groups::list(call, &homes, &board)?;
    Ok(json!({"bots": homes, "acts": true, "groups": groups}))
}

/// Answers a call about one bot or group; `None` for a method that is none.
pub(super) fn answer(call: &Call, kept: &Kept, asked: &Value) -> Option<Result<Value, String>> {
    let text = |key: &str| asked[key].as_str().unwrap_or_default();
    let key = text("key");
    Some(match asked["method"].as_str()? {
        "bot-chats" => chats(call, text("bot")),
        "bot-item" => command(call, &["bots", "items", "show"], &[text("id")]).map(item),
        "bot-start" => once(call, key, || start(call, asked)),
        "bot-answer" => once(call, key, || comment(call, asked, text("need"))),
        // Only a comment: the person has not read what the item may ask by now.
        "bot-comment" => once(call, key, || comment(call, asked, "none")),
        "bot-pause" => pause(call, text("bot"), asked["paused"] == true),
        "bot-schedule" => schedule::of(call, text("bot")),
        "bot-memory" => memory::of(call, text("bot")),
        "bot-group" => groups::show(call, kept, text("id")),
        "bot-group-post" => groups::post(call, asked),
        "bot-group-stop" => groups::stop(call, asked),
        _ => return None,
    })
}

/// The name of the bot `id`: the phone keeps its id, as a name changes.
fn name(call: &Call, id: &str) -> Result<String, String> {
    let bots = store::list(call).map_err(|e| e.message)?;
    let found = bots.iter().find(|bot| bot["id"] == id);
    let name = found.and_then(|bot| bot["name"].as_str());
    Ok(name.ok_or("This bot is no longer on the Mac.")?.to_owned())
}

fn chats(call: &Call, bot: &str) -> Result<Value, String> {
    let listed = command(call, &["bots", "chats"], &[&name(call, bot)?])?;
    let chats = listed["chats"].as_array().into_iter().flatten();
    let chats: Vec<Value> = chats
        .take(CHATS)
        .map(|chat| {
            json!({"id": chat["id"], "title": chat["name"].as_str().unwrap_or("Chat"),
                "standing": chat["chat"], "state": chat["state"], "at": chat["startedAt"]})
        })
        .collect();
    Ok(json!({"chats": chats}))
}

/// The bot's first chat, its Home, or a `separate` one beside it, with its first message.
fn start(call: &Call, asked: &Value) -> Result<Value, String> {
    let name = name(call, asked["bot"].as_str().unwrap_or_default())?;
    let text = asked["text"].as_str().unwrap_or_default();
    let mut words = match asked["separate"] == true {
        true => vec!["bots", "chats", "start"],
        false => vec!["bots", "ask"],
    };
    if asked["yes"] == true {
        words.push("--yes");
    }
    let since = crate::shared::state::now_iso();
    let started = run(call, &words, &[&name, text], &[("via", "phone")]);
    said(started.map(|data| ("started", arrived(call, data, &since))))
}

/// The words `asked` has for an item, as the answer to `need` or to `none`.
fn comment(call: &Call, asked: &Value, need: &str) -> Result<Value, String> {
    let text = |key: &str| asked[key].as_str().unwrap_or_default();
    let answers = format!("--answers={need}");
    let mut words = vec!["bots", "items", "comment", &answers];
    if asked["yes"] == true {
        words.push("--yes");
    }
    let since = crate::shared::state::now_iso();
    let kept = run(
        call,
        &words,
        &[text("id"), text("text")],
        &[("via", "phone")],
    );
    said(kept.map(|mut data| {
        let comment = data["comment"].take();
        let done = if comment["as"] == "answer" {
            "answered"
        } else {
            "sent"
        };
        (done, arrived(call, comment, &since))
    }))
}

/// `data` of a send since `since`, its `waiting` `labelled` when Claude got the words as not the person's.
fn arrived(call: &Call, mut data: Value, since: &str) -> Value {
    if data["waiting"] == "hook"
        && let Some(session) = data["session"].as_str()
        && super::taken(call, session, &data["chars"], since) == Some(true)
    {
        data["waiting"] = json!("labelled");
    }
    data
}

/// What came of words given to a bot: `held` while it is paused, `stale` when what they answer was
/// settled already, `uncertain` when they may have reached the session that is named.
fn said(done: Result<(&str, Value), Value>) -> Result<Value, String> {
    let (status, session, reason) = match &done {
        Ok((_, data)) if data["waiting"] == "paused" => ("held", &Value::Null, &Value::Null),
        Ok((_, data)) if data["waiting"] == "uncertain" => (
            "uncertain",
            &data["session"],
            &json!(crate::sessions::input::handoff::UNCERTAIN),
        ),
        Ok((_, data)) if data["waiting"] == "labelled" => {
            ("uncertain", &data["session"], &json!(super::LABELLED))
        }
        Ok((done, data)) => (*done, &data["session"], &Value::Null),
        Err(e) if e["details"]["stale"] == true => ("stale", &Value::Null, &Value::Null),
        Err(e) if e["details"]["session"].is_string() || e["details"]["sent"] == true => {
            ("uncertain", &e["details"]["session"], &e["message"])
        }
        Err(e) => return stopped(e),
    };
    let mut said = json!({"status": status});
    for (key, value) in [("session", session), ("reason", reason)] {
        if value.is_string() {
            said[key] = value.clone();
        }
    }
    Ok(said)
}

fn pause(call: &Call, bot: &str, paused: bool) -> Result<Value, String> {
    let verb = if paused { "pause" } else { "resume" };
    let done = command(call, &["bots", verb], &[&name(call, bot)?])?;
    let one = &done["items"][0];
    match one["ok"] == true {
        true => Ok(json!({"paused": paused})),
        false => Err(crate::sessions::host::client::js_string(
            &one["error"]["message"],
        )),
    }
}

/// `mesa bots items show` as the phone shows it: each need with its words and what answers it, and the
/// newest entries.
fn item(mut row: Value) -> Value {
    let needs: Vec<Value> = row["needs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(need)
        .collect();
    let mut entries = row["activity"].as_array().cloned().unwrap_or_default();
    entries.iter_mut().for_each(named_files);
    let earlier = entries.len().saturating_sub(ENTRIES);
    let mut out = json!({"needs": needs, "earlier": earlier, "activity": entries[earlier..]});
    for key in [
        "id",
        "number",
        "title",
        "bot",
        "group",
        "state",
        "outcome",
        "reason",
        "doneMeans",
        "dependencies",
        "links",
        "workers",
        "chat",
        "assignee",
    ] {
        if let Some(value) = row.get_mut(key).filter(|v| !v.is_null()) {
            out[key] = value.take();
        }
    }
    if let Some(why) = row["waiting"]["reason"].as_str() {
        out["waiting"] = json!(why);
    } else if let Some(at) = row["snoozedUntil"].as_str().and_then(iso_ms) {
        out["waiting"] = json!(format!(
            "Snoozed until {}",
            crate::shared::local_time::said(at)
        ));
    }
    out
}

/// The files `entry` came with, by their names in its words: the phone cannot open the Mac's copies.
fn named_files(entry: &mut Value) {
    let Some(files) = entry.as_object_mut().and_then(|e| e.shift_remove("files")) else {
        return;
    };
    let files = files.as_array().into_iter().flatten();
    let names: Vec<&str> = files.filter_map(|file| file["name"].as_str()).collect();
    let names = format!("With {}", names.join(", "));
    entry["text"] = json!(match entry["text"].as_str() {
        Some(text) => format!("{text}\n\n{names}"),
        None => names,
    });
}

fn need(need: &Value) -> Value {
    let (gate, question) = (&need["gate"], &need["question"]);
    match need["kind"].as_str() {
        Some("gate") => json!({"kind": "gate", "id": gate["id"], "text": gate["question"],
            "options": gate["options"]}),
        Some("question") => json!({"kind": "question", "id": question["id"],
            "text": question["text"], "session": question["child"]}),
        Some("prompt") => json!({"kind": "prompt", "session": need["session"],
            "text": crate::bots::items::view::home::prompt(&need["state"])}),
        _ => json!({"kind": need["kind"], "text": need["text"].as_str().unwrap_or_default()}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_came_of_words_to_a_bot_says_whether_they_arrived() {
        let sent = said(Ok((
            "sent",
            json!({"session": "home0001", "as": "message"}),
        )));
        assert_eq!(sent, Ok(json!({"status": "sent", "session": "home0001"})));
        // Claude got them in a Terminal as not the person's.
        let labelled = json!({"session": "home0001", "waiting": "labelled"});
        let labelled = said(Ok(("answered", labelled))).unwrap();
        assert_eq!(labelled["status"], "uncertain");
        assert_eq!(labelled["reason"], super::super::LABELLED);
        let held = said(Ok(("started", json!({"waiting": "paused"}))));
        assert_eq!(held, Ok(json!({"status": "held"})));
        let error = |code: &str, details: Value| {
            said(Err(
                json!({"code": code, "message": "No", "details": details}),
            ))
        };
        let left = error("timeout", json!({"session": "chat0001"}));
        assert_eq!(
            left,
            Ok(json!({"status": "uncertain", "session": "chat0001", "reason": "No"}))
        );
        assert_eq!(
            error("usage", json!({"stale": true})).unwrap()["status"],
            "stale"
        );
        let unkept = error("internal", json!({"sent": true, "session": null}));
        assert_eq!(unkept, Ok(json!({"status": "uncertain", "reason": "No"})));
        let ask = json!({"verdict": "ask", "reason": "It deletes"});
        assert_eq!(
            error("guardrail_blocked", ask),
            Ok(json!({"status": "ask", "reason": "It deletes"}))
        );
        assert_eq!(error("usage", Value::Null), Err("No".into()));
    }

    #[test]
    fn a_snooze_and_the_files_of_a_comment_are_said_in_words() {
        let shown = item(
            json!({"snoozedUntil": "2027-01-04T09:00:00.000Z", "activity": [
            {"kind": "comment", "text": "See", "files": [{"name": "a.png", "path": "/x/a.png"}]},
            {"kind": "comment", "files": [{"name": "a.png", "path": "/x/a.png"}, {"name": "b.txt", "path": "/x/b.txt"}]}]}),
        );
        let waiting = shown["waiting"].as_str().unwrap();
        assert!(waiting.starts_with("Snoozed until "), "{waiting}");
        assert_eq!(shown["activity"][0]["text"], "See\n\nWith a.png");
        assert_eq!(shown["activity"][1]["text"], "With a.png, b.txt");
        assert!(!shown.to_string().contains("/x/"));
    }

    #[test]
    fn an_item_keeps_its_newest_entries_and_each_need_its_words() {
        let entry = |n: usize| json!({"kind": "comment", "text": n.to_string()});
        let shown = item(
            json!({"id": "t1", "number": 4, "title": "Pay", "fixProject": "web",
            "needs": [{"kind": "gate", "gate": {"id": "g1", "question": "Ship?", "options": ["Yes", "No"]}},
                {"kind": "prompt", "session": "work0001", "state": "waiting-permission"}],
            "activity": (0..ENTRIES + 2).map(entry).collect::<Vec<_>>()}),
        );
        assert_eq!(shown["needs"][0]["options"], json!(["Yes", "No"]));
        assert_eq!(shown["needs"][1]["text"], "Asks permission");
        assert_eq!(shown["earlier"], 2);
        assert_eq!(shown["activity"][0]["text"], "2");
        assert!(shown.get("fixProject").is_none() && shown.get("chat").is_none());
    }
}
