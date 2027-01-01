//! A team half made, taken back: its bots, their rules and their notes, each as it was before.

use serde_json::Value;

use crate::automations::rules;
use crate::bots::{note, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What a bot about to be made writes.
pub(super) struct Before {
    pub name: String,
    /// Its note as it was, kept from a bot that was removed; none when there was none.
    pub note: Option<String>,
    pub rules: Vec<Value>,
}

/// Each bot of `all` gone again: what could not be taken back.
pub(super) fn undo(call: &Call, config: &Value, all: &[Before]) -> Vec<String> {
    let left = |before: &Before| {
        let failure = one(call, config, before).err()?;
        Some(format!(
            "{} is still there: {}",
            before.name, failure.message
        ))
    };
    all.iter().filter_map(left).collect()
}

fn one(call: &Call, config: &Value, before: &Before) -> Result<(), Failure> {
    for rule in &before.rules {
        rules::replaced(call, rule, &Value::Null)?;
    }
    store::update(call, |bots| {
        bots.retain(|bot| bot["name"] != *before.name);
        Ok(())
    })?;
    note::put_back(config, &before.name, before.note.as_deref())
}
