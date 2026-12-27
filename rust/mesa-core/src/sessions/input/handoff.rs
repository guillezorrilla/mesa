//! A hook pipe and the local file system cannot commit together. Keep the payload visible
//! for manual recovery if the process dies between recording an attempt and saving its result.

use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Accepted,
    Retry,
    Uncertain,
}

pub(crate) const UNCERTAIN: &str =
    "Delivery uncertain. Check the conversation before resending. Automatic retry is off.";

/// Called inside the queue or ledger change, under its lock. A failed checkpoint sends nothing.
/// The outer change replaces this snapshot on a confirmed handoff or a known refusal.
pub(crate) fn checkpoint(file: &Path, mut snapshot: Value, ids: &[&str]) -> bool {
    let items = if snapshot.is_array() {
        &mut snapshot
    } else {
        &mut snapshot["pending"]
    };
    let Some(items) = items.as_array_mut() else {
        return false;
    };
    let mut marked = 0;
    for item in items {
        if item["id"].as_str().is_some_and(|id| ids.contains(&id)) {
            if item["uncertain"] == true {
                return false;
            }
            item["uncertain"] = Value::Bool(true);
            marked += 1;
        }
    }
    if marked != ids.len() || marked == 0 {
        return false;
    }
    let text = format!("{}\n", crate::shared::formats::js_json::pretty(&snapshot));
    crate::shared::state::write_atomic(file, text.as_bytes(), 0o600).is_some()
}
