//! How what was said of an entry reaches the session that asked, and how the command says it did.

use std::process::ExitCode;

use serde_json::Value;

use crate::bots::advisor::log::shown;
use crate::bots::advisor::review::hold;
use crate::bots::advisor::store;
use crate::bots::crew::Crew;
use crate::bots::store as bots;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::sessions::input::send;
use crate::shared::formats::js_json::str_of;

/// What `entry` is, in a word.
pub(super) fn noun(entry: &Value) -> &'static str {
    match entry["kind"].as_str() {
        Some(store::PLAN) => "plan",
        Some(store::PULL) => "pull request",
        _ => "question",
    }
}

/// What the session that asked reads of the settled `entry`.
pub(super) fn prompt(who: &str, entry: &Value) -> String {
    let id = str_of(entry, "id");
    let reason = str_of(entry, "reason");
    let because = match reason.is_empty() {
        true => String::new(),
        false => format!("\nWhy: {reason}"),
    };
    match (str_of(entry, "kind"), str_of(entry, "state")) {
        (store::PLAN, "go") => format!(
            "[mesa] {who} gave your plan {id} the go: carry it out. A new goal, or another plan, needs mesa advisor plan again.{because}"
        ),
        (store::PLAN, _) => format!(
            "[mesa] {who} asks for changes to your plan {id}:\n{reason}\nSend the changed plan with mesa advisor plan."
        ),
        (store::PULL, _) => format!(
            "[mesa] {who} on PR #{} ({}): {}",
            entry["pr"],
            str_of(entry, "url"),
            str_of(entry, "answer")
        ),
        _ => format!(
            "[mesa] {who} answers your question {id}:\n{}{because}",
            str_of(entry, "answer")
        ),
    }
}

/// `prompt` typed into `session`, or why it was not.
pub(in crate::bots::advisor) fn typed(
    call: &Call,
    session: &str,
    prompt: &str,
    flags: send::Flags,
) -> Result<send::Delivered, String> {
    match send::sent_with(call, session, prompt, None, flags) {
        Some(Ok(sent)) => Ok(sent),
        Some(Err(send::Refused::Failed(failure))) => Err(failure.message),
        None => Err("it does not read".to_owned()),
    }
}

/// `prompt` typed into the session that asked, which works again when that was `all` it waited for;
/// a warning when it could not be.
pub(super) fn deliver(
    call: &Call,
    entry: &Value,
    prompt: &str,
    all: bool,
) -> Result<Option<String>, Failure> {
    let crew = Crew::load(call)?;
    let asker = crew.heir(str_of(&entry["author"], "session"));
    let flags = send::Flags {
        asks: true,
        ..Default::default()
    };
    match typed(call, asker, prompt, flags) {
        Ok(sent) => {
            if all {
                hold::unmark(call, asker, None)?;
            }
            Ok(sent.warning)
        }
        Err(why) => Ok(Some(format!("session {asker} was not told: {why}"))),
    }
}

pub(super) fn told(call: &Call, entry: &Value, said: String, warning: Option<String>) -> ExitCode {
    let mut data = shown(entry, &bots::list(call).unwrap_or_default());
    let mut said = said;
    add_warning(&mut data, &mut said, warning);
    say_data(call.json, &data, &said)
}
