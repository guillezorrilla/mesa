//! tickets/ticket.ts `ticketActions` and the CLI's tickets show, assign and progress
//! (commands/tickets/ticket.ts): one ticket by its id (jira:LC-12, github:owner/repo#12,
//! clickup:DOCK-112, linear:ENG-123) or a bare Jira key, its panel read through its provider's
//! row, assigned to the person, or moved to its first in-progress status, each write with a
//! receipt. Each provider's reads and writes are its own module's.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, say_data};
use crate::receipt_write::{self, Action};
use crate::source_fetch::{Got, Sources};
use crate::tickets::{or_code, or_fail};
use crate::{clickup, github_tickets, jira, linear};

/// Each provider's id and name (`PROVIDERS`).
const PROVIDERS: [(&str, &str); 4] = [
    ("jira", "Jira"),
    ("github", "GitHub Issues"),
    ("clickup", "ClickUp"),
    ("linear", "Linear"),
];

/// `qualifiedTicket`: the provider a ticket id such as linear:ENG-123 names, and its key.
pub fn qualified(input: &str) -> Option<(&'static str, &str)> {
    let at = input.find(':').filter(|at| *at > 0)?;
    let named = crate::schema::js_trim(&input[..at]).to_lowercase();
    let (id, _) = PROVIDERS.iter().find(|(id, _)| *id == named)?;
    Some((id, crate::schema::js_trim(&input[at + 1..])))
}

/// `ticketRef`: the provider a ticket id names and its key, else a bare Jira key.
fn ticket_ref(input: &str) -> (&'static str, &str) {
    qualified(input).unwrap_or(("jira", input))
}

/// The row's `key`: `input` as one of the provider's keys, or a usage error.
fn key_of(provider: &str, input: &str) -> Option<Result<String, Failure>> {
    Some(match provider {
        "jira" => {
            let text = crate::schema::js_trim(input);
            if crate::checks::jira_key(text) {
                Ok(text.to_ascii_uppercase())
            } else {
                Err(Failure::new(
                    "usage",
                    format!("{input} is not a Jira issue key"),
                ))
            }
        }
        "github" => github_tickets::key(input),
        "linear" => linear::key(input),
        _ => return clickup::key(input),
    })
}

/// The tickets commands on one ticket.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (provider, given) = ticket_ref(call.one("key")?);
    let key = or_fail!(json, key_of(provider, given));
    let src = Sources::of(call)?;
    let at = call.values.value("site");
    match call.name.as_str() {
        "tickets show" => show(call, &src, provider, &key, at),
        "tickets assign" | "tickets progress" => {
            // A receipt the original would word apart (no vault yet) is settled before any write.
            receipt_write::ready(call)?;
            write(call, &src, provider, &key, at)
        }
        _ => None,
    }
}

/// `show`: the ticket's panel, its id, its provider and its live sessions, and the CLI's text.
fn show(
    call: &Call,
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
) -> Option<ExitCode> {
    let json = call.json;
    let mut data = match provider {
        "jira" => {
            let site = or_fail!(json, jira::site_of(src, at));
            let file = or_code!(crate::ticket_views::read(call));
            let fields = file["fields"].as_array().cloned().unwrap_or_default();
            or_fail!(json, jira::show(src, &site, key, &fields))
        }
        "github" => or_fail!(json, github_tickets::show(src, key)),
        "linear" => or_fail!(json, linear::show(src, key)),
        _ => or_fail!(json, clickup::show(src, key, at)),
    };
    let item = format!("{provider}:{}", key.replacen('#', "/", 1));
    let sessions: Vec<Value> = crate::tickets::live_sessions(call)?
        .into_iter()
        .filter(|(id, _)| *id == item)
        .map(|(_, s)| s)
        .collect();
    data["id"] = json!(format!("{provider}:{key}"));
    data["provider"] = json!(provider);
    data["sessions"] = json!(sessions);
    let text = text(&data)?;
    Some(say_data(json, &data, &text))
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The CLI's text for a ticket's panel.
fn text(data: &Value) -> Option<String> {
    let assignees: Vec<&Value> = match data.get("assignees") {
        Some(all) => all.as_array()?.iter().collect(),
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
    for label in data["labels"].as_array()? {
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
    for live in data["sessions"].as_array()? {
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
    let comments = data["comments"].as_array()?;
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
    Some(lines.join("\n"))
}

/// The row's `place`: where the ticket is, as its receipt names it.
fn place(src: &Sources, provider: &str, at: Option<&str>) -> Got<String> {
    match provider {
        "jira" => Some(jira::site_of(src, at)?.map(|site| s(&site["name"]).to_owned())),
        "github" => Some(Ok("GitHub".into())),
        "linear" => Some(src.sites("linear")?.map(|sites| {
            let first = sites
                .as_ref()
                .and_then(|x| x.first())
                .and_then(|x| x["name"].as_str());
            first.unwrap_or("Linear").to_owned()
        })),
        _ => clickup::place(src, at),
    }
}

/// `assign` and `progress`: the write through the provider's row, with a receipt when it
/// changed something.
fn write(
    call: &Call,
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
) -> Option<ExitCode> {
    let json = call.json;
    let name = PROVIDERS.iter().find(|(id, _)| *id == provider)?.1;
    let place = or_fail!(json, place(src, provider, at));
    let id = format!("{provider}:{key}");
    let mut outputs = json!({"id": id, "where": place});
    let inputs = outputs.clone();
    if call.name == "tickets assign" {
        let assignee = or_fail!(
            json,
            match provider {
                "jira" => jira::assign(src, at, key),
                "github" => github_tickets::assign(src, key),
                "linear" => linear::assign(src, key),
                _ => clickup::assign(src, key, at),
            }
        );
        let summary = format!("Assigned {key} to you in {name}");
        let action = Action {
            kind_type: "action",
            kind: "connection",
            summary,
            project: None,
            inputs,
            outputs,
            ..Default::default()
        };
        let kept = receipt_write::record(call, action)?;
        let text = format!("Assigned {key} to {assignee}");
        return Some(receipt_write::recorded(
            json,
            json!({"key": key, "assignee": assignee}),
            &text,
            kept,
        ));
    }
    let result = or_fail!(
        json,
        match provider {
            "jira" => jira::start(src, at, key),
            // GitHub Issues has no in-progress status: an issue is open or closed, so it stays.
            "github" => Some(Ok(json!({"moved": false}))),
            "linear" => linear::start(src, key),
            _ => clickup::progress(src, key, at),
        }
    );
    let mut data = json!({"key": key});
    for (k, v) in result.as_object()? {
        data[k] = v.clone();
    }
    let status = data["status"].as_str().map(str::to_owned);
    // One that stayed where it was changed nothing: no receipt.
    let (kept, text) = if data["moved"] == true {
        let status = status.unwrap_or_default();
        outputs["status"] = json!(status);
        let summary = format!("Moved {key} to {status} in {name}");
        let action = Action {
            kind_type: "action",
            kind: "connection",
            summary,
            project: None,
            inputs,
            outputs,
            ..Default::default()
        };
        (
            receipt_write::record(call, action)?,
            format!("Moved {key} to {status}"),
        )
    } else {
        let tail = status
            .filter(|t| !t.is_empty())
            .map(|t| format!(" in {t}"))
            .unwrap_or_default();
        ((Value::Null, None), format!("{key} stays{tail}"))
    };
    Some(receipt_write::recorded(json, data, &text, kept))
}
