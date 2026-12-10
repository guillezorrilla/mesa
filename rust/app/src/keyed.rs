//! Commands whose answer is what the Keychain holds for the profile, when it holds nothing: the
//! sources list, the decision models' keys, and the phone's pairing. Anything stored, whose row
//! reads it (an account fetched, a key's last four), goes to the original.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::keychain::none_of;
use crate::output::say_data;

/// The source a tickets command reads first: Jira's site, ClickUp's Workspaces, GitHub's repos,
/// Linear's teams. A view given flags, or repos for a project (its origin read beside), go to the
/// original.
fn ticket_source(call: &Call) -> Option<&'static str> {
    let only = |allowed: &[&str]| {
        call.values
            .names()
            .iter()
            .all(|n| ["json", "profile"].contains(n) || allowed.contains(n))
    };
    match call.name.as_str() {
        "tickets boards" | "tickets filters" | "tickets fields" if only(&["search", "site"]) => {
            Some("atlassian")
        }
        "tickets views add" | "tickets preview" if only(&[]) => Some("atlassian"),
        "tickets locations" | "tickets saved-views" => Some("clickup"),
        "tickets repos" if only(&[]) => Some("github"),
        "tickets teams" | "tickets team" => Some("linear"),
        _ => None,
    }
}

const SOURCES: [(&str, &str); 5] = [
    ("atlassian", "Atlassian"),
    ("notion", "Notion"),
    ("clickup", "ClickUp"),
    ("linear", "Linear"),
    ("github", "GitHub"),
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let profile = crate::profile::name(call)?;
    if let Some(source) = ticket_source(call) {
        // The provider's first read finds no connection, before the profile is opened.
        none_of(&format!("mesa.{profile}.sources"), &[source])?;
        let label = SOURCES.iter().find(|(id, _)| *id == source)?.1;
        let message = format!("{label} is not connected: run mesa sources connect {source}");
        return Some(crate::output::fail_with(
            json,
            "not_found",
            &message,
            Some(json!({"connect": source})),
        ));
    }
    if call.name == "decisions use" {
        let model = call.one("model")?;
        let key = match model {
            "jev" => "typesafe",
            "clef" => "cloudflare",
            // `none` writes the config; an unknown model is checks.rs's.
            _ => return None,
        };
        if let Err(code) = crate::config::open(call)? {
            return Some(code);
        }
        none_of(&format!("mesa-{profile}-decisions"), &[key])?;
        let message = format!("{model} has no key: run mesa decisions key set {key}");
        return Some(crate::output::usage_error(json, &message));
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    match call.name.as_str() {
        "sources list" => {
            let ids: Vec<&str> = SOURCES.iter().map(|(id, _)| *id).collect();
            none_of(&format!("mesa.{profile}.sources"), &ids)?;
            let rows: Vec<Value> = SOURCES
                .iter()
                .map(|(id, label)| json!({"id": id, "label": label, "connected": false, "status": "disconnected"}))
                .collect();
            let cells: Vec<Vec<&str>> = SOURCES
                .iter()
                .map(|(id, _)| vec![*id, "disconnected", "", ""])
                .collect();
            let text = crate::columns::columns(&cells).join("\n");
            Some(say_data(json, &json!({"sources": rows}), &text))
        }
        "decisions key list" => {
            let providers = ["typesafe", "cloudflare"];
            none_of(&format!("mesa-{profile}-decisions"), &providers)?;
            let keys: Vec<Value> = providers
                .iter()
                .map(|p| json!({"provider": p, "set": false}))
                .collect();
            let model = config["decisions"]["model"].as_str()?;
            let cells: Vec<Vec<&str>> = providers.iter().map(|p| vec![*p, "not set"]).collect();
            let mut lines = crate::columns::columns(&cells);
            lines.push(format!("model {model}"));
            Some(say_data(json, &json!({"keys": keys}), &lines.join("\n")))
        }
        // unpair finds no pairing: nothing changed, so no receipt.
        "phone unpair" => {
            none_of(&format!("mesa.{profile}.phone"), &["pairing"])?;
            Some(say_data(
                json,
                &json!({"unpaired": false, "receipt": null}),
                "not paired",
            ))
        }
        "phone status" => {
            none_of(&format!("mesa.{profile}.phone"), &["pairing"])?;
            Some(say_data(json, &json!({"paired": false}), "not paired"))
        }
        _ => None,
    }
}
