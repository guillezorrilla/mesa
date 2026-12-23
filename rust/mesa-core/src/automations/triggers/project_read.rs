//! What one tick read for one project an event rule names: a forge's pull request events or a
//! tracker's ticket views, with the state `automations status` reports for it.

use serde_json::Value;

/// One project's read: its state, and what it read when it did.
pub struct ProjectRead<T> {
    pub project: String,
    pub state: Value,
    pub read: Option<T>,
}

/// The read of `rule`'s project among `reads`: `None` when the project was not read (unsure),
/// `Some(None)` when it was but did not read, which queues nothing and keeps the baseline.
pub fn of<'a, T>(reads: &'a [ProjectRead<T>], rule: &Value) -> Option<Option<&'a T>> {
    let found = reads
        .iter()
        .find(|r| rule["project"] == r.project.as_str())?;
    Some(found.read.as_ref())
}
