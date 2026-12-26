//! The Query library. The caller owns its recent searches, so none are written to the profile.
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};
use crate::logs::cloud::config::view_fields;
use crate::shared::formats::schema::{check, list, obj};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let input = crate::cli::piped::read_stdin().unwrap_or_default();
    let mut fields = view_fields(false);
    fields.retain(|(name, _)| matches!(*name, "text" | "severity" | "filter"));
    let schema = list(obj(fields));
    let given = if input.is_empty() {
        Some(json!([]))
    } else {
        serde_json::from_slice(&input).ok()
    };
    let Ok(Some(Value::Array(items))) = check(&schema, given.as_ref()) else {
        return Some(usage_error(
            call.json,
            "pipe a JSON array of searches (text, severity, filter), newest first",
        ));
    };
    let mut recent = Vec::new();
    for item in items {
        if item != json!({}) && !recent.contains(&item) {
            recent.push(item);
            if recent.len() == 5 {
                break;
            }
        }
    }
    let suggested = json!([
        {"name":"Errors and above", "query":{"severity":"error"}},
        {"name":"HTTP server errors", "query":{"filter":"httpRequest.status>=500"}}
    ]);
    let data = json!({"suggested":suggested, "recent":recent});
    Some(say_data(call.json, &data, &format!("{data:#}")))
}
