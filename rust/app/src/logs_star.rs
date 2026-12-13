//! `logs star` (logs/cloud-service.ts `star`): a GCP project starred in the Logs tab's switcher, or
//! its star taken off with `--off`, the list set through config_set.rs. A project id that does not
//! pass `GCP_PROJECT` is the original's to word.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let project = call.one("project")?;
    if !crate::gcp_config::gcp_project(project) {
        return None;
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let mut starred: Vec<Value> = config["logs"]["starredProjects"].as_array()?.clone();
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
    if let Err(code) = crate::config_set::set(call, "logs.starredProjects", json!(starred))? {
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
