//! `impact mark` (impact/service.ts `impactService().mark`): `momentOf` finds the Moment, a
//! Decision log line that changed something or a receipt that wrote notes, and one `marked` line
//! is appended to the log. A log or receipt this port is not sure of goes to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::decision_log::Filter;
use crate::dispatch::Call;
use crate::impact::written_notes;
use crate::output::{fail, say_data};

/// `impact mark`: `momentOf`, then one `marked` line appended to the Decision log.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let moment = call.one("moment")?;
    let dir = crate::profile::path(call, "decisionLog")?;
    let none = Filter {
        since: None,
        session: None,
        project: None,
    };
    let entries = crate::decision_log::read(Path::new(&dir), &none)?;
    let line = entries.iter().find(|e| {
        e.is_decision()
            && e.text("id") == Some(&crate::decision_log::held(moment))
            && e.fields.get("changed") == Some(&Value::Bool(true))
    });
    let (session, project) = match line {
        Some(e) => (
            e.fields.get("session")?.clone(),
            e.fields.get("project")?.clone(),
        ),
        None => {
            let config = match crate::config::open(call)? {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let vault = Path::new(config["vault"].as_str()?);
            let named = format!("-{moment}.md");
            let file = crate::receipts::files(vault)?
                .into_iter()
                .find(|p| p.ends_with(&named));
            let receipt = match file {
                Some(path) => Some(crate::receipts::read(vault, &path)?),
                None => None,
            };
            // A receipt is a Moment only when it wrote notes to the vault.
            let wrote = match &receipt {
                Some(r) => !written_notes(r)?.is_empty(),
                None => false,
            };
            let (Some(r), true) = (receipt, wrote) else {
                let message = format!("no Moment with id {moment}; see mesa impact --json");
                return Some(fail(call.json, "not_found", &message));
            };
            let field = |k: &str| r.fields.get(k).cloned().unwrap_or(Value::Null);
            (field("session"), field("project"))
        }
    };
    let undo = call.values.given("undo");
    let mark = if undo {
        Value::Null
    } else {
        json!("not-right")
    };
    let mut line = Map::new();
    line.insert("session".into(), session);
    line.insert("project".into(), project);
    line.insert("status".into(), json!("marked"));
    line.insert("moment".into(), json!(moment));
    line.insert("mark".into(), mark.clone());
    crate::decision_log::append(Path::new(&dir), line);
    let text = if undo {
        format!("cleared the mark on {moment}")
    } else {
        format!("marked {moment} not right")
    };
    Some(say_data(
        call.json,
        &json!({"moment": moment, "mark": mark}),
        &text,
    ))
}
