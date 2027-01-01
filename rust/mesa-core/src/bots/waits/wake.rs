//! A wait that is over, told to the bot: how it ended and its note, in the chat that made it, once
//! that can take a prompt and the bot has budget left.

use serde_json::{Value, json};

use crate::automations::action::Done;
use crate::automations::holder::WAITING;
use crate::automations::to_bot;
use crate::bots::crew::{self, Crew, is_home};
use crate::bots::{store, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::input::send;

/// How the wait of a `once` trigger ended, in words.
pub(crate) fn outcome(trigger: &Value) -> String {
    let text = |key: &str| trigger[key].as_str().unwrap_or_default();
    let on = format!("pull request #{}", trigger["pr"]);
    match (text("value"), text("previous")) {
        ("time", _) => "its time came".to_owned(),
        ("checks", _) if text("state") == "failing" => {
            format!(
                "the checks of {on} finished, and these did not pass: {}",
                text("check")
            )
        }
        ("checks", _) => format!("the checks of {on} finished and passed"),
        ("review", _) => format!("{on} got a review"),
        ("comment", _) => format!("{on} got a comment"),
        ("merged", _) => format!("{on} was merged"),
        ("closed", _) => format!("{on} was closed without a merge"),
        ("expired", _) if text("state") == "unread" => {
            format!("it expired, and Mesa could not read {on}, so look at it yourself")
        }
        ("expired", "checks") => format!("it expired before the checks of {on} finished"),
        ("expired", "closed") => format!("it expired, and {on} is still open"),
        ("expired", what) => format!("it expired with no {what} on {on}"),
        _ => "it was cancelled".to_owned(),
    }
}

/// The prompt of a wait with the note `note`, what was said on the pull request quoted as data.
pub(crate) fn text(note: &str, trigger: &Value) -> String {
    let whose = match trigger["session"].is_string() {
        true => ["A wait you made", "Your note"],
        false => ["A wait the person made for you", "Their note"],
    };
    let link = trigger["prUrl"].as_str();
    let link = link.map_or(String::new(), |url| format!(" ({url})"));
    let text = format!(
        "[mesa] {} is over: {}{link}. {}:\n{note}",
        whose[0],
        outcome(trigger),
        whose[1]
    );
    if trigger.get("event").is_none() {
        return text;
    }
    let text = format!(
        "{text}\n\nOnly the first new one is here: read the pull request for any after it."
    );
    let mut said = trigger.clone();
    said["kind"] = json!("pr");
    crate::automations::run_event::with_event(&text, &said)
}

/// The chat of the bot that hears of `run` once it can: none for its Home, which is opened when it
/// is not there. A `WAITING` failure holds the run while the bot is paused, busy or over its budget.
pub(crate) fn ready(call: &Call, run: &Value) -> Result<Option<Value>, Failure> {
    let name = run["rule"]["bot"].as_str().unwrap_or_default();
    let crew = Crew::load(call)?;
    let by = run["trigger"]["session"].as_str();
    let chat = by
        .and_then(|by| crew.asker(name, by))
        .filter(|chat| !is_home(chat));
    let chat = match chat {
        Some(chat) if crate::bots::home::is_up(call, chat)? => Some(chat.clone()),
        _ => None,
    };
    let bot = store::get(call, name)?;
    match &chat {
        Some(chat) if !store::is_paused(&bot) => idle(call, chat)?,
        _ => to_bot::ready(call, name, None)?,
    }
    // One whose usage does not read goes ahead, as its rules do.
    if usage::over_budget(call, &bot).unwrap_or(false) {
        let message = format!("{name} has spent its budget for the week");
        return Err(Failure::new(WAITING, message));
    }
    Ok(chat)
}

fn idle(call: &Call, chat: &Value) -> Result<(), Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    if chat.get("sleeping").is_some() {
        return Ok(());
    }
    let rows = crew::board(call)?;
    let row = rows.iter().find(|r| r["id"] == chat["id"]);
    match to_bot::busy(chat, row, to_bot::threshold(call)?) {
        Some(why) => {
            let message = format!(
                "waiting for session {}: {why}",
                chat["id"].as_str().unwrap_or_default()
            );
            Err(Failure::new(WAITING, message))
        }
        None => Ok(()),
    }
}

/// `text` typed into `chat`, a session of the bot that is not its Home.
pub(crate) fn tell(call: &Call, chat: &Value, text: &str, approved: bool) -> Done {
    let id = chat["id"].as_str().unwrap_or_default();
    let flags = send::Flags {
        yes: approved,
        no_from: true,
        ..Default::default()
    };
    let at = crate::shared::state::now_iso();
    let sent = send::sent_with(call, id, text, None, flags)
        .ok_or_else(|| Failure::internal(format!("could not send to session {id}")))?;
    match sent {
        Ok(sent) => {
            let data = json!({"session": id, "at": at, "receipt": sent.receipt});
            Ok((data, sent.warning))
        }
        Err(send::Refused::Failed(failure)) => Err(failure),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_comes_after_how_its_wait_ended() {
        let time =
            json!({"kind": "once", "value": "time", "previous": "time", "session": "home0001"});
        assert_eq!(
            text("Ask for the tide report", &time),
            "[mesa] A wait you made is over: its time came. Your note:\nAsk for the tide report"
        );
        let pr = json!({"kind": "once", "value": "merged", "previous": "checks", "pr": 7,
            "prUrl": "https://github.com/acme/web/pull/7"});
        assert_eq!(
            text("Close the item", &pr),
            "[mesa] A wait the person made for you is over: pull request #7 was merged (https://github.com/acme/web/pull/7). Their note:\nClose the item"
        );
    }

    #[test]
    fn what_was_said_there_is_quoted_as_data() {
        let url = "https://github.com/acme/web/pull/7";
        let comment = json!({"kind": "once", "value": "comment", "previous": "comment", "session": "home0001",
            "pr": 7, "prUrl": url, "url": url, "event": "comment", "author": "pebble", "trusted": true,
            "excerpt": "Run the migration first"});
        let text = text("Answer it", &comment);
        let fence = crate::shared::text::untrusted::FENCE;
        assert!(text.contains("any after it.\n\n[mesa] Text in "), "{text}");
        assert!(
            text.contains(&format!("```{fence}\n  Run the migration first")),
            "{text}"
        );
    }
}
