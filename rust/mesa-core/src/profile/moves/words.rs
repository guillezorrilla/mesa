//! What both moves say in the same words.

use serde_json::Value;

use crate::impact::report::counted;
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
    let count = |&(kind, n): &(&str, usize)| match kind {
        "automation" => counted(n, "Automation"),
        "import" => counted(n, "imported note"),
        "tasks" => counted(n, "task list"),
        "tickets" => counted(n, "ticket setting"),
        "vault" if n > 1 => counted(n, "vault file"),
        _ => counted(n, kind),
    };
    let counts: Vec<String> = counts.iter().map(count).collect();
    counts.join(", ")
}

/// What stays because it has not ended, whether its terminal is there or gone.
pub(super) const NOT_ENDED: &str = "Sessions that have not ended stay. End each one with mesa stop, also one whose terminal is gone, then run this again:";

/// A unit on a line of its own: its key, its title when that says more, and why.
pub(super) fn line(unit: &Value) -> String {
    let (key, title) = (str_of(unit, "key"), str_of(unit, "title"));
    let name = match key.ends_with(title) {
        true => key.to_owned(),
        false => format!("{key}  {title}"),
    };
    let why = unit["why"].as_str().map(|why| format!(": {why}"));
    format!("  {name}{}", why.unwrap_or_default())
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
