//! `mesa bots items comment`: words on an open item, kept in its activity. The person's answer what
//! the item asks, or else wake its bot in the chat the item belongs to; a session's are only kept.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::{bot_of, checked, label, owned, position, view};
use crate::bots::home;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::sessions::input::send;
use crate::tasks::activity::{self, PERSON};
use crate::tasks::commands::{change, peek, resolved};
use crate::tasks::file::is_closed;

const COMMENT_CHARS: usize = 4_000;

/// What became of a comment: what the answer says of it, the entry it is kept as (none when what it
/// answered keeps it), and a warning.
type Passed = (Value, Option<Value>, Option<String>);

pub(super) fn comment(call: &Call) -> Result<ExitCode, Failure> {
    let id = owned(call)?;
    let text = checked(call.arg("text"), "a comment", COMMENT_CHARS)?;
    let (tasks, _) = peek(&super::file(call))?;
    let item = &tasks[position(&tasks, &id)?];
    if is_closed(item) {
        return Err(Failure::usage(format!(
            "{} is closed; open it again to comment: mesa bots items reopen {}",
            label(item),
            item["number"]
        )));
    }
    // Sent before it is kept: one that is refused leaves nothing behind.
    let (said, entry, warning) = match activity::actor() == PERSON {
        true => passed(call, item, &id, &text)?,
        false if call.values.given("answers") => {
            return Err(Failure::usage(
                "only the person answers what an item asks them",
            ));
        }
        false => (
            json!({"as": "note"}),
            Some(json!({"kind": "comment"})),
            None,
        ),
    };
    // It went already: a failure from here on says so, and a repeat would be a second one.
    let went = |failure: Failure| match said["as"] == "note" {
        true => failure,
        false => failure.with(json!({"sent": true, "session": said["session"]})),
    };
    if let Some(mut entry) = entry {
        entry["at"] = json!(crate::shared::state::now_iso());
        entry["by"] = json!(activity::actor());
        entry["text"] = json!(text);
        change(call, &super::file(call), |mut tasks, gates| {
            let at = position(&tasks, &id)?;
            keep(&mut tasks[at], entry);
            Ok((tasks, gates, ()))
        })
        .map_err(went)?;
    }
    let (mut data, mut line) = view::row_of(call, &id).map_err(went)?;
    line.push_str(match (said["as"].as_str(), said["waiting"] == "paused") {
        (Some("answer"), _) => "\nit answers what the item asked",
        (Some("message"), true) => "\nits bot is paused and gets it on resume",
        (Some("message"), false) => "\nits bot was told",
        _ => "\nkept on the item",
    });
    data["comment"] = said;
    add_warning(&mut data, &mut line, warning);
    Ok(say_data(call.json, &data, &line))
}

/// The person's `text` given to what `item` asks, else to its bot.
fn passed(call: &Call, item: &Value, id: &str, text: &str) -> Result<Passed, Failure> {
    let needs = view::needs_of(call, id)?;
    let asks = |need: &Value| {
        let of = need["gate"]["id"]
            .as_str()
            .or(need["question"]["id"].as_str());
        of.map(str::to_owned)
    };
    let only = call.values.value("answers");
    let asked = |only: &str| needs.iter().any(|n| asks(n).as_deref() == Some(only));
    let stale = match only {
        Some("none") if needs.iter().any(|n| asks(n).is_some()) => Some("asks something now"),
        Some("none") | None => None,
        Some(only) => (!asked(only)).then_some("no longer waits for that answer"),
    };
    if let Some(why) = stale {
        let message = format!(
            "{} {why}; see mesa bots items show {}",
            label(item),
            item["number"]
        );
        return Err(Failure::usage(message).with(json!({"stale": true})));
    }
    for need in needs {
        if only.is_some() && asks(&need).as_deref() != only {
            continue;
        }
        if let Some(gate) = need["gate"]["id"].as_str() {
            let file = super::file(call);
            resolved(call, &file, gate, text, true)?;
            return Ok((json!({"as": "answer", "gate": gate}), None, None));
        }
        if let Some(question) = need["question"]["id"].as_str() {
            let (sent, _) = crate::reports::reply::replied(call, question, text, send::flags(call))
                .ok_or_else(|| Failure::internal("the reports do not read"))??;
            let entry = json!({"kind": "answered", "question": question});
            let warning = sent["warning"].as_str().map(str::to_owned);
            let mut said = json!({"as": "answer", "question": question,
                "session": need["question"]["child"]});
            if let Some(waiting) = sent["sent"]["waiting"].as_str() {
                said["waiting"] = json!(waiting);
            }
            return Ok((said, Some(entry), warning));
        }
    }
    let Some(bot) = bot_of(call, item)? else {
        return Err(Failure::internal("the item has no bot"));
    };
    let n = &item["number"];
    // By number only: what a bot wrote in the title is no word of the person's.
    let message = format!("Comment on item #{n} (mesa bots items show {n}):\n\n{text}");
    let chat = item["coordinator"].as_str();
    let told = home::tell(call, &bot, chat, &message, send::flags(call))?;
    let entry = json!({"kind": "comment"});
    Ok((told.data("message"), Some(entry), told.warning))
}

/// `entry` on `item`. The look at a worker's reports may have kept the first line of an answer already.
fn keep(item: &mut Value, entry: Value) {
    let same = |e: &&mut Value| {
        entry["kind"] == "answered" && e["kind"] == "answered" && e["question"] == entry["question"]
    };
    let kept = item["activity"].as_array_mut();
    match kept.and_then(|all| all.iter_mut().find(same)) {
        Some(kept) => kept["text"] = entry["text"].clone(),
        None => activity::add(item, entry),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_kept_once_and_whole() {
        let mut item = json!({"number": 1, "activity": [
            {"kind": "answered", "question": "q-1", "text": "Yes"}]});
        keep(
            &mut item,
            json!({"kind": "answered", "question": "q-1", "text": "Yes\nin metres"}),
        );
        keep(
            &mut item,
            json!({"kind": "comment", "text": "And the table"}),
        );
        assert_eq!(item["activity"][0]["text"], "Yes\nin metres");
        assert_eq!(activity::entries(&item).len(), 2);
    }
}
