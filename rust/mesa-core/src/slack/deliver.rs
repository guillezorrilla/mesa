//! The asks on their way to a bot's Home: each typed once that Home is idle, in the order they came.

use std::path::Path;

use serde_json::{Value, json};

use crate::automations::holder::WAITING;
use crate::automations::to_bot;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::input::send::Flags;
use crate::shared::state;
use crate::slack::hand::{self, No, refuse};
use crate::slack::{asks, prompt, settings};

/// Types the first queued ask of each bot whose Home can take it: whether any is left to look at.
pub(crate) fn look(call: &Call, file: &Path) -> bool {
    let mut open = asks::all(file);
    open.retain(|m| m["ask"]["state"] == asks::QUEUED);
    let mut busy: Vec<&Value> = Vec::new();
    for mention in &open {
        let bot = &mention["ask"]["bot"]["id"];
        // One after the other: the next waits for the turn this one starts.
        if busy.contains(&bot) {
            continue;
        }
        busy.push(bot);
        if let Err(failure) = deliver(call, file, mention) {
            let id = mention["ask"]["id"].as_str().unwrap_or_default();
            eprintln!("{id} waits: {}", failure.message);
        }
    }
    !open.is_empty()
}

/// The queued ask of `mention` typed into its bot's Home, left queued while that is busy.
fn deliver(call: &Call, file: &Path, mention: &Value) -> Result<(), Failure> {
    let id = mention["ask"]["id"].as_str().unwrap_or_default();
    let Some(slack) = settings::read(call)? else {
        return Ok(());
    };
    let bots = store::list(call)?;
    let Some(bot) = store::by_id(&bots, &mention["ask"]["bot"]["id"]) else {
        refuse(call, file, id, &No::Gone);
        return Ok(());
    };
    if store::is_paused(bot) {
        refuse(call, file, id, &No::Paused);
        return Ok(());
    }
    let name = bot["name"].as_str().unwrap_or_default();
    match to_bot::ready(call, name) {
        Err(failure) if failure.code == WAITING => return Ok(()),
        ready => ready?,
    }
    let (_, words) = hand::words(&slack, &bots, mention);
    let text = prompt::block(&slack, mention, id, &words);
    // Asked here and not by the send, whose receipt of a stop would hold the words.
    let check = crate::decisions::guardrail::check(call, &text, bot["project"].as_str())
        .ok_or_else(|| Failure::internal("the guardrail does not answer"))?;
    if check.verdict != "allow" {
        refuse(call, file, id, &No::Guardrail(check.reason));
        return Ok(());
    }
    // Sent before it is typed: a listener that dies between the two never types it twice.
    let sent = asks::change(file, id, &[asks::QUEUED], |ask| {
        ask.insert("state".into(), json!(asks::SENT));
        ask.insert("sentAt".into(), json!(state::now_iso()));
    });
    if !sent.ok_or_else(|| Failure::internal("the ask could not be saved"))? {
        return Ok(());
    }
    let flags = Flags {
        no_from: true,
        ..Default::default()
    };
    match crate::bots::home::asked(call, name, &text, flags) {
        Ok(asked) => {
            let _ = asks::change(file, id, &[asks::SENT], |ask| {
                ask.insert("sentAt".into(), json!(asked.at));
                ask.insert("session".into(), json!(asked.session));
            });
            // Its work takes minutes: the first sign that it was heard.
            hand::say(call, file, id, |_, bot, _| format!("{bot} is on it."));
        }
        Err(failure) => refuse(call, file, id, &No::Home(failure.message)),
    }
    Ok(())
}
