//! One ticket whole, as `mesa tickets show` prints it and a panel draws it, read through its
//! provider's row.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::service::{or_code, or_fail};
use crate::tickets::{clickup, github, jira, linear};

/// `show`: the ticket's panel, its id, its provider and its live sessions, and the CLI's text.
pub(super) fn show(
    call: &Call,
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
) -> Option<ExitCode> {
    let json = call.json;
    let fields = match provider {
        "jira" => {
            let file = or_code!(crate::tickets::views::read(call));
            file["fields"].as_array().cloned().unwrap_or_default()
        }
        _ => Vec::new(),
    };
    let mut data = or_fail!(json, read(src, provider, key, at, &fields));
    let dir = crate::profile::context::path_of(call, "sessions");
    let Some(live) = crate::tickets::service::live_sessions(call) else {
        return Some(crate::profile::fresh::unlisted(std::path::Path::new(&dir)).answer(json));
    };
    let sessions = crate::tickets::service::sessions_from(&live, provider, key);
    data["id"] = json!(format!("{provider}:{key}"));
    data["provider"] = json!(provider);
    data["sessions"] = json!(sessions);
    Some(say_data(json, &data, &text(&data)))
}

/// The ticket as its provider gives it, a Jira one with `fields` too.
pub(super) fn read(
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
    fields: &[Value],
) -> Got<Value> {
    match provider {
        "jira" => match jira::site_of(src, at)? {
            Ok(site) => jira::show(src, &site, key, fields),
            Err(failure) => Some(Err(failure)),
        },
        "github" => github::show(src, key),
        "linear" => linear::show(src, key),
        _ => clickup::show(src, key, at),
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The CLI's text for a ticket's panel.
fn text(data: &Value) -> String {
    let list = |k: &str| data[k].as_array().map_or(&[][..], Vec::as_slice);
    let assignees: Vec<&Value> = match data.get("assignees") {
        Some(_) => list("assignees").iter().collect(),
        None if data["assignee"].is_object() => vec![&data["assignee"]],
        None => Vec::new(),
    };
    let people = if assignees.is_empty() {
        "Unassigned".to_owned()
    } else {
        let names: Vec<&str> = assignees.iter().map(|a| s(&a["name"])).collect();
        let you = if data["mine"] == true { " (you)" } else { "" };
        format!("{}{you}", names.join(", "))
    };
    let mut facts = vec![s(&data["status"]).to_owned()];
    facts.push(s(&data["priority"]).to_owned());
    facts.push(people);
    for label in list("labels") {
        facts.push(
            label
                .as_str()
                .unwrap_or_else(|| s(&label["name"]))
                .to_owned(),
        );
    }
    facts.retain(|f| !f.is_empty());
    let mut lines = vec![
        format!("{}: {}", s(&data["key"]), s(&data["summary"])),
        facts.join(" \u{b7} "),
        s(&data["url"]).to_owned(),
    ];
    for live in list("sessions") {
        lines.push(format!(
            "Live in {} ({})",
            s(&live["project"]),
            s(&live["id"])
        ));
    }
    lines.push(String::new());
    let description = s(&data["description"]);
    lines.push(
        if description.is_empty() {
            "No description."
        } else {
            description
        }
        .to_owned(),
    );
    let comments = list("comments");
    if !comments.is_empty() {
        lines.push(String::new());
    }
    for c in comments {
        lines.push(format!(
            "{}, {}:\n{}",
            s(&c["author"]),
            s(&c["created"]),
            s(&c["markdown"])
        ));
    }
    lines.join("\n")
}
