//! A separate chat with a bot, for one job: it has the bot's purpose, memory, goals and settings and
//! a context of its own, beside the Home and never in place of it. Only the person starts one. It
//! borrows the bot's worktree as a Slack thread does (brief.rs says to change nothing in it).

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::{held, id_of, input, is_up, thread::Thread, typed};
use crate::automations::to_bot;
use crate::bots::crew::{self, Crew};
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::sessions::end::stop::sleep_marked;
use crate::sessions::input::send;
use crate::sessions::record::store as records;
use crate::shared::formats::schema::js_trim;
use crate::shared::text::untrusted;

/// A title taken from the first message is cut here; one the person gives has the same limit.
pub(super) const TITLE_CHARS: usize = 60;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "bots chats start" => start(call),
        "bots chats close" => close(call),
        _ => list(call),
    }
}

/// Whether the separate chat `r` is open, closed by the person or ended.
fn standing(r: &Value) -> &'static str {
    match (crew::is_over(r), r["sleeping"]["closed"] == true) {
        (true, _) => "ended",
        (_, true) => "closed",
        _ => "open",
    }
}

/// `mesa bots chats`: the separate chats of a bot, newest first, one that was resumed or handed off
/// as the session it goes on in; an archived one is left out.
fn list(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    if let Some(words) = call.values.value("search") {
        return super::chat_search::search(call, &bot, words);
    }
    let crew = Crew::load(call)?;
    let board = crew::board(call)?;
    let own = |r: &&Value| {
        let id = r["id"].as_str().unwrap_or_default();
        let listed = r["bot"] == bot["name"] && r.get("archivedAt").is_none();
        // A group's chat is read in the group.
        let grouped = r.get("botGroup").is_some();
        listed && !grouped && crew::is_separate(r) && crew.heir(id) == id
    };
    let mut chats: Vec<&Value> = crew.records().filter(own).collect();
    chats.sort_by_key(|r| std::cmp::Reverse((r["startedAt"].as_str(), r["id"].as_str())));
    let rows: Vec<Value> = chats
        .into_iter()
        .map(|r| {
            let mut now = board
                .iter()
                .find(|b| b["id"] == r["id"])
                .unwrap_or(r)
                .clone();
            now["managed"] = json!(true);
            let mut row = crate::cli::commands::agent_row(&now);
            row["chat"] = json!(standing(r));
            row
        })
        .collect();
    let line = |row: &Value| {
        let text = |key: &str| row[key].as_str().unwrap_or_default();
        format!("{}  {}  {}", text("id"), text("chat"), text("name"))
    };
    let lines: Vec<String> = rows.iter().map(line).collect();
    let text = match lines.is_empty() {
        true => "no separate chats".to_owned(),
        false => lines.join("\n"),
    };
    Ok(say_data(
        call.json,
        &json!({"bot": bot["name"], "chats": rows}),
        &text,
    ))
}

/// The title of a chat: the one given, else the first line of its first message.
fn title(given: Option<&str>, text: &str) -> Result<String, Failure> {
    let first = js_trim(text).lines().next().unwrap_or_default();
    let title = untrusted::short(given.unwrap_or(first), TITLE_CHARS).unwrap_or_default();
    match title.is_empty() {
        true => Err(Failure::usage("the title is empty")),
        false => Ok(title),
    }
}

/// `mesa bots chats start`.
fn start(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    let text = call.arg("text");
    if js_trim(text).is_empty() {
        return Err(Failure::usage("nothing to start with: the text is empty"));
    }
    let chat = Thread {
        name: title(call.values.value("title"), text)?,
        ..Thread::separate()
    };
    let (data, said) = begin(call, call.arg("name"), chat, text)?;
    Ok(say_data(call.json, &data, &said))
}

/// A new separate chat `chat` of the bot `name`, given its first message: the command's data and words.
/// One that could not take it is not kept, so the person starts it again with nothing left behind; a
/// failure that leaves one names it.
pub(super) fn begin(
    call: &Call,
    name: &str,
    chat: Thread,
    text: &str,
) -> Result<(Value, String), Failure> {
    let config = crate::profile::config::opened(call)?;
    let (name, opened) = super::alone(call, name, |bot| {
        let name = bot["name"].as_str().unwrap_or_default();
        if store::is_paused(bot) {
            return Err(Failure::usage(held::refusal(name)));
        }
        let opened = super::start(call, config, bot, Some(&chat))?;
        Ok((name.to_owned(), opened))
    })?;
    let id = id_of(&opened.record);
    // Others open the Home meanwhile: this waits for the agent of this chat alone.
    let asked = match input(call, opened, false) {
        Ok(ready) => typed(call, ready, text, send::flags(call)),
        // It may ask something before it takes input, which only the person answers.
        Err(failure) => {
            let chat = Crew::load(call)?.record(&id).cloned().unwrap_or_default();
            return Err(match is_up(call, &chat)? {
                true => Failure::new("timeout", format!("chat {id} started, but its agent takes no input yet, so your message was not sent: look at it (mesa attach {id}), then send it there")).with(json!({"session": id})),
                false => dropped(call, &id, failure),
            });
        }
    };
    let asked = asked.map_err(|failure| match send::typed_nothing(&failure) {
        true => dropped(call, &id, failure),
        false => Failure::new(
            failure.code,
            format!(
                "{}. Chat {id} was started: look at it before you start another",
                failure.message
            ),
        )
        .with(json!({"session": id})),
    })?;
    let mut data = asked.sent.result;
    data.insert("bot".into(), json!(name));
    data.insert("session".into(), json!(id));
    data.insert("title".into(), json!(chat.name));
    data.insert("receipt".into(), asked.sent.receipt);
    let mut said = format!("started {id} with {name}: {}", chat.name);
    let mut data = data.into();
    add_warning(&mut data, &mut said, asked.sent.warning);
    Ok((data, said))
}

/// What `text` says typed into the separate chat `chat` of the bot `name`, woken when it sleeps, or into a
/// new one with the title and record keys `new` when it cannot go on: the chat's session. `text` is told
/// whether the chat is new.
pub(crate) fn go_on(
    call: &Call,
    name: &str,
    chat: Option<&str>,
    new: (String, Map<String, Value>),
    text: impl Fn(bool) -> String,
) -> Result<String, Failure> {
    let config = crate::profile::config::opened(call)?;
    let open = match chat {
        Some(chat) => super::alone(call, name, |bot| {
            let crew = Crew::load(call)?;
            match crew.record(crew.heir(chat)).filter(|r| !crew::is_over(r)) {
                Some(found) => super::thread::again(call, &config, bot, &crew, found),
                None => Ok(None),
            }
        })?,
        None => None,
    };
    if let Some(open) = open {
        let ready = input(call, open, false)?;
        return Ok(typed(call, ready, &text(false), send::flags(call))?.session);
    }
    let (title, also) = new;
    let thread = Thread {
        name: title,
        also,
        ..Thread::separate()
    };
    let (data, _) = begin(call, name, thread, &text(true))?;
    Ok(data["session"].as_str().unwrap_or_default().to_owned())
}

/// `failure`, the chat `id` it left empty archived.
fn dropped(call: &Call, id: &str, mut failure: Failure) -> Failure {
    let gone = crate::sessions::ops::archived(call, id).map(|_| {
        // It never worked in a folder it was handed, which the session before it can take back.
        records::edit(&crew::sessions(call), id, |r| {
            r.shift_remove("worktree").is_some()
        });
    });
    if let Err(err) = gone {
        let more = format!(". Session {id} is still there: {}", err.message);
        failure.message.push_str(&more);
    }
    failure
}

/// `mesa bots chats close`: the chat put to sleep and marked closed, so its agent quits and its
/// history stays. Whatever wakes it (a message, `mesa wake`, in Chat view a worker's report) opens it again.
/// Several are closed each on its own, so one that must stay open holds up no other.
fn close(call: &Call) -> Result<ExitCode, Failure> {
    if !call.rest("more").is_empty() {
        return super::pause::each(call, "session", |id| closed(call, id));
    }
    let (data, text) = closed(call, call.arg("session"))?;
    Ok(say_data(call.json, &data, &text))
}

fn closed(call: &Call, id: &str) -> Result<(Value, String), Failure> {
    let crew = Crew::load(call)?;
    let chat = crew
        .record(id)
        .ok_or_else(|| Failure::new("not_found", format!("no session {id}; see mesa sessions")))?;
    if !crew::is_separate(chat) {
        let message = format!("{id} is no separate chat of a bot; see mesa bots chats <name>");
        return Err(Failure::usage(message));
    }
    let said = || {
        let data = json!({"session": id, "bot": chat["bot"], "chat": "closed"});
        let text = format!("closed {id}; mesa wake {id} opens it again");
        Ok((data, text))
    };
    match standing(chat) {
        "closed" => return said(),
        "ended" => {
            let message = format!("session {id} has ended; mesa resume {id} continues it");
            return Err(Failure::usage(message));
        }
        _ => {}
    }
    let refuse = |why: &str| Err(Failure::usage(format!("{id} stays open: {why}")));
    if chat["agentSessionId"].as_str().is_none_or(str::is_empty) {
        return refuse("its conversation has no id yet, so it could not be opened again");
    }
    let rows = crew::board(call)?;
    if crew.at_work_under(id, &rows) {
        return refuse("a worker it started is working or waits on you");
    }
    let dir = crew::sessions(call);
    let mark = json!({"at": crate::shared::state::now_iso(), "closed": true});
    if chat.get("sleeping").is_none() {
        let row = rows.iter().find(|row| row["id"] == id).unwrap_or(chat);
        let state = &row["lastState"];
        if to_bot::just_asked(chat, row) || state["state"] == "working" || send::waiting(row) {
            return refuse("it is in a turn or waits on you");
        }
        if is_up(call, chat)? {
            let may = |now: &Value| to_bot::unused(now, &state["at"]);
            return match sleep_marked(call, &dir, id, mark, may).map_err(Failure::internal)? {
                true => said(),
                false => refuse("a message for it waits, or it was asked just now"),
            };
        }
    }
    // It sleeps already, or its window is gone, as after a restart of the Mac: no agent to quit.
    let asleep = chat.get("sleeping").cloned();
    let mut closed = false;
    records::edit(&dir, id, |r| {
        // Woken or ended since it was read, it is left as it is.
        closed = r.get("sleeping") == asleep.as_ref() && !r.contains_key("endedAt");
        if closed {
            r.insert("sleeping".into(), mark.clone());
        }
        true
    })
    .ok_or_else(|| Failure::internal(format!("session {id}'s record could not be written")))?;
    if !closed {
        return refuse("it was used just now");
    }
    said()
}

/// The separate chat `id`, whose job is done, put to sleep when nothing goes on in it: its agent quits,
/// and whatever is said to it, or the person looking at it, wakes it. One that stays up is no failure.
pub(crate) fn rest(call: &Call, crew: &Crew, id: &str) -> Result<(), Failure> {
    let rows = crew::board(call)?;
    let Some(row) = rows.iter().find(|row| row["id"] == id) else {
        return Ok(());
    };
    let Some(chat) = crew.record(id).filter(|r| !crew::is_over(r)) else {
        return Ok(());
    };
    let state = &row["lastState"];
    let busy = state["state"] == "working" || send::waiting(row) || crew.at_work_under(id, &rows);
    let known = chat["agentSessionId"]
        .as_str()
        .is_some_and(|s| !s.is_empty());
    if busy || !known || chat.get("sleeping").is_some() || !is_up(call, chat)? {
        return Ok(());
    }
    let may = |now: &Value| to_bot::unused(now, &state["at"]);
    crate::sessions::end::stop::put_to_sleep(call, &crew::sessions(call), id, may)
        .map(drop)
        .map_err(Failure::internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_is_titled_by_its_first_line_unless_it_is_given_one() {
        let of = |given, text| title(given, text).map_err(|failure| failure.code);
        assert_eq!(
            of(None, "\n Count the boats \nall"),
            Ok("Count the boats".into())
        );
        assert_eq!(of(Some("Boats"), "Count"), Ok("Boats".into()));
        assert_eq!(of(Some("  "), "Count"), Err("usage"));
        assert_eq!(of(None, &"x".repeat(90)).map(|t| t.len()), Ok(TITLE_CHARS));
    }
}
