//! The connection receipt of what Mesa did to a pull request on its provider.

use serde_json::{Value, json};

use crate::receipts::write::Action;
use crate::shared::formats::js_json;

/// It names the pull request, then what `more` has of what was asked.
pub(super) fn receipt(
    project: &str,
    number: f64,
    summary: String,
    more: Value,
    outputs: Value,
) -> Action {
    let mut inputs = json!({"project": project, "number": js_json::number(number)});
    for (key, value) in more.as_object().into_iter().flatten() {
        inputs[key] = value.clone();
    }
    Action {
        kind_type: "action",
        kind: "connection",
        summary,
        project: Some(project.to_owned()),
        inputs,
        outputs,
        ..Default::default()
    }
}
