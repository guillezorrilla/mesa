//! How a closed finding ended, and a closed one that came back.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::{close, free, label, position, view};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::tasks::activity;
use crate::tasks::file::{is_closed, is_live, retried, with_states};

/// What `close --as` takes, each with the state it leaves and how the person reads it.
const OUTCOMES: [(&str, &str, &str); 5] = [
    ("recovered", "succeeded", "recovered"),
    ("fixed", "succeeded", "already fixed"),
    ("not-valid", "cancelled", "discarded, not valid"),
    ("wont-fix", "cancelled", "discarded, won't fix"),
    ("duplicate", "cancelled", "discarded, duplicate"),
];
pub(crate) const NAMES: &[&str] = &["recovered", "fixed", "not-valid", "wont-fix", "duplicate"];

fn of(name: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    OUTCOMES.iter().find(|(known, ..)| *known == name)
}

/// The words for how `item` ended, when it was closed with an outcome.
pub(super) fn said(item: &Value) -> Option<&'static str> {
    of(item["outcome"].as_str()?).map(|(.., words)| *words)
}

/// Whether the person or the bot said `item` needs no fix, so a later check leaves it closed.
fn discarded(item: &Value) -> bool {
    item["outcome"]
        .as_str()
        .and_then(of)
        .is_some_and(|(_, state, _)| *state == "cancelled")
}

/// `mesa bots items close`.
pub(super) fn end(item: &mut Value, call: &Call) -> Result<(), Failure> {
    if !is_live(item) {
        let state = item["state"].as_str().unwrap_or_default();
        return Err(Failure::usage(format!(
            "{} is closed already: {state}",
            label(item)
        )));
    }
    free(item)?;
    let reason = call.values.value("reason");
    let reason = reason.map(|r| super::checked(r, "the reason", super::REASON_CHARS));
    let reason = reason.transpose()?;
    let Some(name) = call.values.value("as") else {
        let state = if reason.is_some() {
            "cancelled"
        } else {
            "succeeded"
        };
        close(item, state, reason);
        return Ok(());
    };
    let Some((name, state, _)) = of(name) else {
        let message = format!("--as is {}, not {name}", NAMES.join(", "));
        return Err(Failure::usage(message));
    };
    if *name == "recovered" && reason.is_none() {
        return Err(Failure::usage(
            "say what shows it recovered: --reason \"<the run that passed>\"",
        ));
    }
    close(item, state, reason);
    item["outcome"] = json!(name);
    Ok(())
}

/// Refuses a session that would undo a discard without saying what is new.
pub(super) fn may_return(item: &Value) -> Result<(), Failure> {
    if !discarded(item) || activity::actor() == activity::PERSON {
        return Ok(());
    }
    let n = label(item);
    Err(Failure::usage(format!(
        "{n} was discarded; with new evidence: mesa bots items reopen {} --reason \"<what is new>\"",
        item["number"]
    )))
}

/// Takes from `item`, open again, what only its last end said.
pub(super) fn forget(item: &mut Value) {
    if let Some(item) = item.as_object_mut() {
        item.shift_remove("outcome");
        // A fix that merged before it came back did not hold.
        item.shift_remove("fixes");
    }
}

/// `mesa bots items reopen`: the closed item open again with its history, and why.
pub(super) fn reopen(call: &Call) -> Result<ExitCode, Failure> {
    let reason = call.values.value("reason");
    let reason = reason.map(|r| super::checked(r, "the reason", super::REASON_CHARS));
    let reason = reason.transpose()?;
    if reason.is_none() && activity::actor() != activity::PERSON {
        return Err(Failure::usage(
            "say what came back: --reason \"<the new evidence>\"",
        ));
    }
    let id = super::owned(call)?;
    crate::tasks::commands::change(call, &super::file(call), |mut tasks, gates| {
        let at = position(&tasks, &id)?;
        if !is_closed(&tasks[at]) {
            return Err(Failure::usage(format!("{} is open", label(&tasks[at]))));
        }
        let was = tasks[at]["state"].clone();
        tasks[at] = retried(tasks[at].clone());
        forget(&mut tasks[at]);
        let mut tasks = with_states(tasks);
        let mut entry = json!({"at": crate::shared::state::now_iso(), "kind": "state",
            "by": activity::actor(), "from": was, "to": tasks[at]["state"]});
        if let Some(reason) = &reason {
            entry["text"] = json!(reason);
        }
        activity::add(&mut tasks[at], entry);
        Ok((tasks, gates, ()))
    })?;
    view::said(call, &id)
}

/// When and why `item`, open now, last came back; none for one never closed, or opened again with
/// no reason.
pub(super) fn came_back(item: &Value) -> Option<Value> {
    let ended = |e: &&Value| {
        matches!(
            e["from"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        )
    };
    let last = activity::entries(item)
        .iter()
        .rev()
        .filter(|e| e["kind"] == "state")
        .find(ended)?;
    let text = last.get("text").filter(|_| !is_closed(item))?;
    Some(json!({"at": last["at"], "text": text}))
}
