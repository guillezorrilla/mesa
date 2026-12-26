//! `mesa prs setup` (prs/service.ts `setup`): each registered project's provider, and its CLI's state
//! with what is next to run.

pub mod accounts;

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::prs::reach::projects::providers;
use crate::prs::reach::provider::{cli_of, probe};

/// `setupRow`.
pub(crate) fn setup_row(project: &str, found: Option<(&str, &Value)>) -> Value {
    let Some((provider, state)) = found else {
        return json!({"project": project, "provider": null, "cli": null, "state": null, "next": null});
    };
    let (cli, _, install, sign_in) = cli_of(provider);
    let next = match state["state"].as_str() {
        Some("missing") => json!(install),
        Some("unauthenticated") => json!(sign_in),
        Some("unavailable") => json!(format!("{cli} --version")),
        _ => Value::Null,
    };
    let mut row =
        json!({"project": project, "provider": provider, "cli": cli, "state": state["state"]});
    if let Some(version) = state.get("version") {
        row["version"] = version.clone();
    }
    row["next"] = next;
    row
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let rows = match providers(call, call.values.value("project")) {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    // One probe per provider, shared by its projects.
    let mut probes: Vec<(&str, Value)> = Vec::new();
    let mut accounts: Option<Vec<Value>> = None;
    let mut data = Vec::new();
    for (name, provider, elsewhere) in &rows {
        if let Some((p, _)) = provider
            && !probes.iter().any(|(q, _)| q == p)
        {
            probes.push((p, probe(p)));
        }
        let found = provider
            .as_ref()
            .and_then(|(p, _)| probes.iter().find(|(q, _)| q == p))
            .map(|(q, s)| (*q, s));
        let mut row = setup_row(name, found);
        if *elsewhere {
            row["elsewhere"] = json!(true);
        }
        // Only on this Mac: who it can be put on GitHub as, read once for every such project.
        if found.is_none() && !*elsewhere {
            row["create"] = json!(crate::prs::setup::accounts::sign_in_and_create());
            let accounts = accounts.get_or_insert_with(crate::prs::setup::accounts::github);
            if !accounts.is_empty() {
                row["accounts"] = json!(accounts);
            }
        }
        data.push(row);
    }
    let cells: Vec<Vec<String>> = data
        .iter()
        .map(|r| {
            let cell = |k: &str| r[k].as_str().unwrap_or_default().to_owned();
            let provider = r["provider"]
                .as_str()
                .unwrap_or("no PR provider")
                .to_owned();
            vec![
                cell("project"),
                provider,
                cell("cli"),
                cell("state"),
                cell("next"),
            ]
        })
        .collect();
    let refs: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let text = crate::cli::columns::columns(&refs).join("\n");
    Some(say_data(call.json, &Value::Array(data), &text))
}
