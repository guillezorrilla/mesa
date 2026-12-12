//! Cloud Logs commands whose first step runs gcloud: with no gcloud on PATH, core's `gcloudError`
//! for a missing one. Every other outcome needs gcloud, and goes to the original.

use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;

const INSTALL_URL: &str = "https://cloud.google.com/sdk/docs/install";

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs projects" => {}
        "logs views import-metrics" if call.values.value("project").is_some() => {}
        _ => return None,
    }
    if crate::which::on_path("gcloud") {
        return None;
    }
    let message = format!(
        "gcloud is not installed: install the Google Cloud CLI ({INSTALL_URL}), then run gcloud auth login"
    );
    let details = json!({"reason": "gcloud_missing", "fix": INSTALL_URL});
    Some(crate::output::fail_with(
        call.json,
        "not_found",
        &message,
        Some(details),
    ))
}
