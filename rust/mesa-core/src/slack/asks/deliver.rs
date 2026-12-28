//! The asks on their way to a bot: each typed into its thread's session once that is idle, those of
//! one thread in the order they came.

use std::path::Path;

use serde_json::{Value, json};

use crate::automations::holder::WAITING;
use crate::automations::to_bot;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::input::send::Flags;
use crate::shared::state;
use crate::slack::asks::check::barred;
use crate::slack::asks::prompt;
use crate::slack::asks::refusal::{Refusal, refuse, unfit};
use crate::slack::asks::threads;
use crate::slack::posting::tell::tell;
use crate::slack::{asks, settings};

/// Types the first queued ask of each thread whose session can take it: whether any is left to look at.
pub(crate) fn look(call: &Call, file: &Path) -> bool {
    let open = asks::in_state(file, &[asks::QUEUED, asks::SENT]);
    // A thread's session answers one ask at a time, so each turn that ends is the turn of the ask it took.
    let (sent, queued): (Vec<&Value>, Vec<&Value>) =
        open.iter().partition(|m| m["ask"]["state"] == asks::SENT);
    let session = |m: &Value| (m["ask"]["bot"]["id"].clone(), threads::at(m));
    let mut busy: Vec<_> = sent.iter().map(|m| session(m)).collect();
    for mention in &queued {
        let session = session(mention);
        // One after the other: the next waits for the turn this one starts.
        if busy.contains(&session) {
            continue;
        }
        busy.push(session);
        if let Err(failure) = deliver(call, file, mention) {
            let id = mention["ask"]["id"].as_str().unwrap_or_default();
            eprintln!("{id} waits: {}", failure.message);
        }
    }
    !queued.is_empty()
}

/// The queued ask of `mention` typed into its thread's session, left queued while that is busy or
/// has no place.
fn deliver(call: &Call, file: &Path, mention: &Value) -> Result<(), Failure> {
    let id = mention["ask"]["id"].as_str().unwrap_or_default();
    let Some(slack) = settings::read(call)? else {
        return Ok(());
    };
    // The listener comes past the gate once, when it starts, and lives for days.
    if let Ok(Some(managed)) = crate::profile::managed::current() {
        crate::signin::keep(call, &managed, false);
    }
    let bots = store::list(call)?;
    let Some(bot) = store::by_id(&bots, &mention["ask"]["bot"]["id"]) else {
        let refusal = match mention["ask"].get("bot") {
            Some(_) => Refusal::Gone,
            None => Refusal::NoBot,
        };
        refuse(call, file, id, &refusal);
        return Ok(());
    };
    // Read against its own bot alone: one made since it was queued takes no word of it.
    let (_, words) = prompt::words(&slack, std::slice::from_ref(bot), mention);
    // Looked at again: its listener may have died before it refused it.
    if let Some(refusal) = unfit(bot, &words) {
        refuse(call, file, id, &refusal);
        return Ok(());
    }
    let name = bot["name"].as_str().unwrap_or_default();
    let thread = threads::of(mention);
    match to_bot::ready(call, name, Some(&thread)) {
        Err(failure) if failure.code == WAITING => return Ok(()),
        ready => ready?,
    }
    if !threads::room(call, file, name, &thread)? {
        return Ok(());
    }
    let text = prompt::block(&slack, mention, id, &words);
    // Asked here and not by the send, whose receipt of a stop would hold the words.
    let check = crate::decisions::guardrail::check(call, &text, bot["project"].as_str())
        .ok_or_else(|| Failure::internal("the guardrail does not answer"))?;
    if check.verdict != "allow" {
        refuse(call, file, id, &Refusal::Guardrail(check.reason));
        return Ok(());
    }
    let home = match crate::bots::home::taking_input(call, name, Some(&thread)) {
        // Its agent still starts, or asks the person whether to trust the folder.
        Err(failure) if failure.code == "timeout" => return Err(failure),
        Err(failure) => {
            refuse(call, file, id, &Refusal::Session(failure.message));
            return Ok(());
        }
        Ok(home) => home,
    };
    // Read again, now that the wait is over: the person may have changed who can ask.
    let Some(slack) = settings::read(call)? else {
        return Ok(());
    };
    if let Some(why) = barred(&slack, mention) {
        refuse(call, file, id, &Refusal::Barred(why));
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
    match crate::bots::home::typed(call, home, &text, flags) {
        Ok(asked) => {
            let _ = asks::change(file, id, &[asks::SENT], |ask| {
                ask.insert("sentAt".into(), json!(asked.at));
                ask.insert("session".into(), json!(asked.session));
            });
            // Its work takes minutes: the first sign that it was heard.
            tell(call, file, id, |_, bot, _| format!("{bot} is on it."));
        }
        Err(failure) => refuse(call, file, id, &Refusal::Session(failure.message)),
    }
    Ok(())
}
