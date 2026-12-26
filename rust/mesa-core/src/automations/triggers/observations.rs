//! The ids an event rule saw on its last look, kept in the ledger's observations as
//! `<key>:<id>` beside the rule's own `<key>`.

use std::collections::HashSet;

use serde_json::{Map, Value};

/// The ids kept under rule `key`, taken out of `observations`: the caller puts back those still
/// listed, so an id no longer listed is dropped. The rule's own `key` entry stays.
pub fn take_seen(observations: &mut Map<String, Value>, key: &str) -> HashSet<String> {
    let prefix = format!("{key}:");
    let seen = observations
        .keys()
        .filter_map(|k| k.strip_prefix(&prefix).map(str::to_owned))
        .collect();
    observations.retain(|k, _| !k.starts_with(&prefix));
    seen
}
