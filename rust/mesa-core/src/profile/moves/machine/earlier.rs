//! The move that went to a machine before: whether there is one, whether that machine still answers under its
//! name, and whether the move can be gone on with.

use serde_json::{Value, json};

use super::wire::Seen;
use crate::cli::output::Failure;
use crate::profile::moves::journal::{Journal, On, OnMachine};
use crate::profile::moves::key::Key;
use crate::profile::moves::side::Side;

/// The move to the machine `name`, or that there is none.
pub(super) fn found(from: &Side, name: &str) -> Result<Journal, Failure> {
    Journal::to_machine(from, name)?.ok_or_else(|| {
        Failure::new(
            "not_found",
            format!("nothing of this Mac was moved to {name}"),
        )
    })
}

/// Whether the machine is another one than `journal` went to, under the same name: nothing of it is there.
/// Nothing is placed before there is a profile.
pub(super) fn made_again(journal: &Journal, seen: &Seen) -> bool {
    seen.vault.is_none() || journal.mark().is_some() && !seen.came
}

/// What the person should know of the ones that are `on` on another machine than the one that answers: Mesa
/// cannot see whether that one still runs them.
pub(super) fn elsewhere(on: Option<&On>) -> Vec<Value> {
    let row = |kind: &str, name: &str| {
        let why = "it was turned on on another machine of this name, and is paused on this Mac. If that one still runs, turn it off there before you turn it on here";
        json!({"key": Key::new(kind, name), "title": name, "why": why})
    };
    let all = on.into_iter().flat_map(|on| {
        let bots = on.bots.iter().map(move |name| row("bot", name));
        bots.chain(
            on.automations
                .iter()
                .map(move |name| row("automation", name)),
        )
    });
    all.collect()
}

/// Refuses to go on with a move whose undo was cut off.
pub(super) fn not_undoing(journal: &Journal, name: &str) -> Result<(), Failure> {
    match &journal.machine {
        Some(own) if own.undoing => Err(Failure::usage(format!(
            "taking this move back was cut off: run mesa machines moves undo {name} again first"
        ))),
        _ => Ok(()),
    }
}

/// Has `journal` go on with the machine `name`, which answered `seen`; when that is another one than the copy
/// went to, what the person should know.
pub(super) fn gone_on(
    journal: &mut Journal,
    seen: &Seen,
    name: &str,
) -> Result<Vec<Value>, Failure> {
    if !made_again(journal, seen) {
        not_undoing(journal, name)?;
        return Ok(Vec::new());
    }
    journal.kept.clear();
    // What was on there is not started on this one: it is paused here, so the person turns it on.
    let on = journal.machine.take().and_then(|own| own.on);
    let rows = elsewhere(on.as_ref());
    journal.machine = Some(OnMachine {
        on,
        ..OnMachine::default()
    });
    Ok(rows)
}
