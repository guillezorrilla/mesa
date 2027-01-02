//! What a bot is for and what it remembers, as the phone reads it (`mesa bots memory`).

use serde_json::{Value, json};

use super::{command, name};
use crate::bots::note;
use crate::cli::dispatch::Call;

/// The newest archived lines that are sent: a message to the phone holds 600 KB.
const ARCHIVED: usize = 100;

pub(super) fn of(call: &Call, bot: &str) -> Result<Value, String> {
    let name = name(call, bot)?;
    let config = crate::profile::config::opened(call).map_err(|e| e.message)?;
    let body = note::body(&config, &name).map_err(|e| e.message)?;
    let mut memory = command(call, &["bots", "memory"], &[&name])?;
    let lines = memory["lines"].take();
    let upkeep = &memory["upkeep"];
    // Only the change its last tidy-up made, for what that did in words.
    let changes = memory["changes"].as_array().into_iter().flatten();
    let changes: Vec<&Value> = changes
        .filter(|change| change["id"] == upkeep["last"]["change"])
        .collect();
    let archived = memory["archived"].as_array().cloned().unwrap_or_default();
    let earlier = archived.len().saturating_sub(ARCHIVED);
    Ok(
        json!({"purpose": note::text::purpose(&body), "lines": lines, "leftOut": memory["leftOut"],
        "archived": archived[earlier..], "earlier": earlier, "changes": changes,
        "upkeep": {"every": upkeep["every"], "last": upkeep["last"],
            "next": upkeep["next"]}}),
    )
}
