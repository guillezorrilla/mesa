//! `mesa sidebar tabs` with no change: the tabs `sidebarTabs` (core's profile/sidebar-tabs.ts) reads
//! from the config, and the style. A change writes the config, which the original does.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;

const OPTIONAL: [&str; 2] = ["reviews", "logs"];

fn label(id: &str) -> &'static str {
    match id {
        "sessions" => "Sessions",
        "projects" => "Projects",
        "reviews" => "Reviews",
        _ => "Logs",
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let given = ["show", "hide", "order"]
        .iter()
        .filter(|f| call.values.given(f))
        .count();
    if given > 1 {
        return Some(crate::output::usage_error(
            call.json,
            "give one of --show, --hide or --order",
        ));
    }
    if given == 1 {
        return None;
    }
    let config = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let tabs = tabs(&config)?;
    let style = config["sidebar"]["tabStyle"].as_str()?;
    let rows: Vec<Vec<&str>> = tabs
        .iter()
        .map(|t| {
            vec![
                t["id"].as_str().unwrap_or_default(),
                if t["shown"] == true {
                    "shown"
                } else {
                    "hidden"
                },
                if t["fixed"] == true { "always" } else { "" },
            ]
        })
        .collect();
    let mut lines = crate::columns::columns(&rows);
    lines.push(format!("style: {style}"));
    let data = json!({"tabs": tabs, "style": style});
    Some(crate::output::say_data(call.json, &data, &lines.join("\n")))
}

/// Sessions and Projects, then the optional tabs in `sidebar.tabs`' order (an unknown or repeated
/// id dropped) and a missing one after them, Logs shown as `logs.cloudTab` says.
fn tabs(config: &Value) -> Option<Vec<Value>> {
    let stored = match &config["sidebar"]["tabs"] {
        Value::Null => Vec::new(),
        Value::Array(tabs) => tabs.clone(),
        _ => return None,
    };
    let mut listed: Vec<(String, bool)> = Vec::new();
    for tab in &stored {
        let id = tab["id"].as_str()?;
        let shown = tab["shown"].as_bool()?;
        if OPTIONAL.contains(&id) && !listed.iter().any(|(l, _)| l == id) {
            listed.push((id.to_owned(), shown));
        }
    }
    for id in OPTIONAL {
        if !listed.iter().any(|(l, _)| l == id) {
            let shown = id != "logs" || config["logs"]["cloudTab"].as_bool().unwrap_or(true);
            listed.push((id.to_owned(), shown));
        }
    }
    let tab = |id: &str, shown: bool, fixed: bool| json!({"id": id, "label": label(id), "shown": shown, "fixed": fixed});
    let mut all = vec![tab("sessions", true, true), tab("projects", true, true)];
    all.extend(listed.iter().map(|(id, shown)| tab(id, *shown, false)));
    Some(all)
}
