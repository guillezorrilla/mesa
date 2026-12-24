//! A ticket's label, in one shape for every tracker.

use serde_json::{Value, json};

/// The label `name`, with its color where the tracker gives one.
pub(super) fn label(name: &Value, color: &Value) -> Value {
    let mut out = json!({"name": name});
    if color.as_str().is_some_and(|c| !c.is_empty()) {
        out["color"] = color.clone();
    }
    out
}
