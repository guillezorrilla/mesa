//! What one tick read for one project an event rule names: a forge's pull request events or a
//! tracker's ticket views, with the state `automations status` reports for it.

use serde_json::Value;

/// One project's read: its state, and what it read when it did.
pub struct ProjectRead<T> {
    pub project: String,
    pub state: Value,
    pub read: Option<T>,
}

/// A saved view shared by several projects has one read, independent of the bot's Home.
pub(crate) fn scope(rule: &Value) -> Option<String> {
    match rule["savedView"].as_str() {
        Some(view) => Some(format!("view: {view}")),
        None => rule["project"].as_str().map(str::to_owned),
    }
}

/// The read of `rule`'s project among `reads`: `None` when the project was not read (unsure),
/// `Some(None)` when it was but did not read, which queues nothing and keeps the baseline.
pub fn of<'a, T>(reads: &'a [ProjectRead<T>], rule: &Value) -> Option<Option<&'a T>> {
    let scope = scope(rule)?;
    let found = reads.iter().find(|r| scope == r.project)?;
    Some(found.read.as_ref())
}
