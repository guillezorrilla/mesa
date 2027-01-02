//! The groups of bots as the phone has them: each in a row, one chat of it with who works on what, a
//! post and a stop. Each through `mesa bots groups`, whose rules and refusals hold here too.

use serde_json::{Value, json};

use super::command;
use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::phone::answer::{once::once, run, stopped};
use crate::phone::serve::rows::Kept;
use crate::sessions::input::send::waiting;

/// The newest messages that are sent, as many as fit: a message to the phone holds 600 KB.
const MESSAGES: usize = 60;
const BYTES: usize = 400_000;

/// A session at work, for a person who looks at its bot.
fn works(row: &Value) -> bool {
    row["lastState"]["state"] == "working"
}

/// Every group, with what waits on the person from its bots, which `homes` counts, and who works.
/// None when a group's log does not read: the phone still has its bots, and the Mac says why.
pub(super) fn list(call: &Call, homes: &[Value], board: &[Value]) -> Result<Vec<Value>, String> {
    let Ok(groups) = command(call, &["bots", "groups"], &[]) else {
        return Ok(Vec::new());
    };
    let groups = groups["groups"].as_array().cloned().unwrap_or_default();
    if groups.is_empty() {
        return Ok(groups);
    }
    let crew = Crew::load(call).map_err(|e| e.message)?;
    let row = |group: &Value| {
        let members = || group["members"].as_array().into_iter().flatten();
        let of = |bot: &Value| homes.iter().find(|home| home["name"] == *bot);
        let needs = members().filter_map(|bot| of(bot)?["needsYou"].as_u64());
        let working = members().filter(|bot| {
            let turn = turn(group, bot).is_some_and(|turn| turn["state"] != "waiting");
            turn || sessions(&crew, board, bot).any(works)
        });
        json!({"id": group["id"], "name": group["name"], "lead": group["lead"],
            "members": group["members"], "needsYou": needs.sum::<u64>(),
            "working": working.collect::<Vec<&Value>>(), "last": group["last"]})
    };
    Ok(groups.iter().map(row).collect())
}

/// The turn of `bot` in `group` that waits or runs.
fn turn<'a>(group: &'a Value, bot: &Value) -> Option<&'a Value> {
    let mut open = group["open"].as_array().into_iter().flatten();
    open.find(|turn| turn["bot"] == *bot)
}

/// The sessions of `bot` on the board, its workers' too.
fn sessions<'a>(
    crew: &'a Crew,
    board: &'a [Value],
    bot: &'a Value,
) -> impl Iterator<Item = &'a Value> {
    board.iter().filter(move |row| {
        let of = row["id"].as_str().and_then(|id| crew.bot_of(id));
        row["managed"] == true && of.is_some() && of == bot.as_str()
    })
}

/// The chat `id` of a group: its newest messages, its bots and what each does now.
pub(super) fn show(call: &Call, kept: &Kept, id: &str) -> Result<Value, String> {
    let count = format!("--count={MESSAGES}");
    let group = command(call, &["bots", "groups", "show", &count], &[id])?;
    let board = kept.board(call)?;
    let crew = Crew::load(call).map_err(|e| e.message)?;
    let members = || group["members"].as_array().into_iter().flatten();
    let mut bots = crate::bots::store::list(call).map_err(|e| e.message)?;
    bots.retain(|bot| members().any(|name| *name == bot["name"]));
    let homes =
        crate::bots::items::view::home::list(call, &bots, board.clone()).map_err(|e| e.message)?;
    let members: Vec<Value> = members()
        .map(|bot| {
            let home = homes.iter().find(|home| home["name"] == *bot);
            let need = home.and_then(|home| home["needs"].get(0));
            member(&group, bot, need, &crew, &board)
        })
        .collect();
    let messages = group["messages"].as_array().into_iter().flatten();
    let messages: Vec<Value> = messages.map(message).collect();
    let from = messages.len() - newest(&messages);
    Ok(
        json!({"id": group["id"], "chat": group["chat"], "chats": group["chats"],
        "name": group["name"], "lead": group["lead"], "replies": group["replies"],
        "members": members, "open": group["open"].as_array().map_or(0, Vec::len),
        "messages": messages[from..], "more": group["more"] == true || from > 0}),
    )
}

/// A message with only what it has: the group's log keeps an empty field for what it has none of.
fn message(message: &Value) -> Value {
    let fields = ["n", "at", "text", "from", "bot", "to", "took"];
    let fields = fields.into_iter().filter(|key| !message[*key].is_null());
    Value::Object(
        fields
            .map(|key| (key.to_owned(), message[key].clone()))
            .collect(),
    )
}

/// How many of `messages`, from the newest, fit in one answer: the last one always.
fn newest(messages: &[Value]) -> usize {
    let mut bytes = 0;
    let fit = messages.iter().rev().take_while(|message| {
        bytes += message.to_string().len();
        bytes <= BYTES
    });
    fit.count().max(messages.len().min(1))
}

/// A bot of `group`: whether it asks the person, works, is next or rests, the item it is on, the
/// session where that is seen, and the first `need` of its Home, where that waits on the person.
fn member(group: &Value, bot: &Value, need: Option<&Value>, crew: &Crew, board: &[Value]) -> Value {
    let turn = turn(group, bot);
    let own = || sessions(crew, board, bot);
    let asks = own().find(|row| waiting(row));
    let working = own().find(|row| works(row));
    let state = match turn {
        _ if asks.is_some() || need.is_some() => "needs-you",
        Some(turn) if turn["state"] != "waiting" => "working",
        _ if working.is_some() => "working",
        Some(_) => "next",
        None => "idle",
    };
    let here = own().find(|row| row["botGroup"] == group["chat"]);
    let session = asks.or(here).or(working).map(|row| &row["id"]);
    let home = || crew.home(bot.as_str()?).map(|home| &home["id"]);
    let mut items = group["items"].as_array().into_iter().flatten();
    let item = items.find(|item| item["bot"] == *bot && item["group"] == "inProgress");
    let mut shown = json!({"name": bot, "state": state, "session": session.or_else(home),
        "role": group["roles"].get(bot.as_str().unwrap_or_default())});
    if let Some(need) = need.filter(|_| asks.is_none()) {
        shown["need"] = need.clone();
    }
    if let Some(item) = item {
        shown["item"] = json!({"id": item["id"], "number": item["number"], "title": item["title"]});
    }
    shown
}

/// The person's words in a group's chat, to one of its bots, to everyone, or to whom it answers by.
pub(super) fn post(call: &Call, asked: &Value) -> Result<Value, String> {
    let text = |key: &str| asked[key].as_str().unwrap_or_default();
    once(call, text("key"), || {
        let to = asked["to"].as_str().map(|to| format!("--to={to}"));
        let mut words = vec!["bots", "groups", "post"];
        words.extend(to.as_deref());
        match run(call, &words, &[text("id"), text("text")], &[]) {
            Ok(_) => Ok(json!({"status": "sent"})),
            Err(e) => stopped(&e),
        }
    })
}

/// Every turn in a group's chat stopped, or those of one `bot`.
pub(super) fn stop(call: &Call, asked: &Value) -> Result<Value, String> {
    let bot = asked["bot"].as_str().map(|bot| format!("--bot={bot}"));
    let mut words = vec!["bots", "groups", "stop"];
    words.extend(bot.as_deref());
    let done = command(call, &words, &[asked["id"].as_str().unwrap_or_default()])?;
    // A turn whose agent could not be interrupted works on.
    let warning = done.get("warning").filter(|warning| !warning.is_null());
    Ok(json!({"stopped": done["stopped"], "warning": warning}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_asks_before_it_works_and_rests_last() {
        let crew = Crew::of(vec![
            json!({"id": "home0001", "bot": "scout"}),
            json!({"id": "reef0001", "bot": "reef", "botChat": true, "botGroup": "g1"}),
            json!({"id": "work0001", "parent": "home0001"}),
        ]);
        let group = json!({"chat": "g1", "open": [{"bot": "reef", "state": "waiting"}],
            "roles": {"reef": "developer"},
            "items": [{"id": "t1", "number": 4, "title": "Pay", "bot": "reef", "group": "inProgress"}]});
        let row = |id: &str, state: &str| {
            json!({"id": id, "managed": true, "lastState": {"state": state},
            "botGroup": if id == "reef0001" { json!("g1") } else { Value::Null }})
        };
        let of = |bot: &str, board: &[Value]| {
            let shown = member(&group, &json!(bot), None, &crew, board);
            (shown["state"].clone(), shown["session"].clone())
        };
        assert_eq!(of("scout", &[]), (json!("idle"), json!("home0001")));
        assert_eq!(of("reef", &[]).0, "next");
        let board = [
            row("work0001", "working"),
            row("reef0001", "waiting-question"),
        ];
        assert_eq!(of("scout", &board), (json!("working"), json!("work0001")));
        assert_eq!(of("reef", &board), (json!("needs-you"), json!("reef0001")));
        let gate = json!({"id": "t2", "number": 5, "title": "Ship?", "gate": "g1"});
        let scout = member(&group, &json!("scout"), Some(&gate), &crew, &[]);
        assert_eq!(
            (&scout["state"], &scout["need"]),
            (&json!("needs-you"), &gate)
        );
        let reef = member(&group, &json!("reef"), None, &crew, &board);
        assert_eq!(
            (&reef["role"], &reef["item"]["number"]),
            (&json!("developer"), &json!(4))
        );
    }

    #[test]
    fn a_long_chat_keeps_what_fits_from_its_newest() {
        let long = json!({"text": "x".repeat(BYTES / 2)});
        assert_eq!(
            newest(&[long.clone(), long.clone(), json!({"text": "Hi"})]),
            2
        );
        assert_eq!(newest(&[json!({"text": "x".repeat(BYTES)})]), 1);
        assert_eq!(newest(&[]), 0);
    }
}
