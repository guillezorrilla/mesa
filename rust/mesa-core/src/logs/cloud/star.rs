//! `logs star` (logs/cloud-service.ts `star`): a GCP project starred in the Logs tab's switcher, or
//! its star taken off with `--off`, the list set through profile/config_set.rs, once the id passes
//! `GCP_PROJECT`.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let project = call.arg("project");
    // parseWith(GCP_PROJECT, project, 'project').
    if !crate::logs::cloud::config::gcp_project(project) {
        let message = "must be a GCP project id";
        let details = json!({"issues": [{"path": "", "message": message}]});
        let full = format!("project: (root): {message}");
        return Some(crate::cli::output::fail_with(
            call.json,
            "invalid_config",
            &full,
            Some(details),
        ));
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let mut starred: Vec<Value> = config["logs"]["starredProjects"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if call.values.given("off") {
        starred.retain(|p| p != project);
    } else {
        // `[...new Set([...starredProjects, project])]`
        let mut seen = Vec::new();
        starred.push(json!(project));
        starred.retain(|p| {
            let first = !seen.contains(p);
            seen.push(p.clone());
            first
        });
    }
    if let Err(code) = crate::profile::config_set::set(call, "logs.starredProjects", json!(starred))
    {
        return Some(code);
    }
    let names: Vec<&str> = starred.iter().filter_map(Value::as_str).collect();
    let text = if names.is_empty() {
        "no starred projects".into()
    } else {
        names.join("\n")
    };
    Some(say_data(call.json, &json!({"starred": starred}), &text))
}
