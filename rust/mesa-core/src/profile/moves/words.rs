//! What both moves say in the same words.

use serde_json::Value;

use crate::shared::formats::js_json::str_of;

pub(super) fn list<'a>(data: &'a Value, key: &str) -> &'a [Value] {
    data[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// How many units of each kind go.
pub(super) fn counts(data: &Value) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for unit in list(data, "goes") {
        let kind = str_of(unit, "kind");
        match counts.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => counts.push((kind, 1)),
        }
    }
    let counts: Vec<String> = counts
        .iter()
        .map(|(kind, n)| format!("{n} {kind}"))
        .collect();
    counts.join(", ")
}

/// What an end of a move removed, as `done` says it, and what stays with why.
pub(super) fn ended(data: &Value, done: &str) -> String {
    let mut lines = vec![format!("{} {done}", data["removed"])];
    for unit in list(data, "stays") {
        lines.push(format!(
            "  stays: {}: {}",
            str_of(unit, "key"),
            str_of(unit, "why")
        ));
    }
    lines.join("\n")
}
