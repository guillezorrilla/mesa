//! `impact mark` (impact/service.ts `impactService().mark`): `momentOf` finds the Moment, a
//! Decision log line that changed something or a receipt that wrote notes, and one `marked` line
//! is appended to the log. A log or receipt that does not read is an error.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data};
use crate::decisions::log::Filter;
use crate::impact::report::written_notes;

/// `impact mark`: `momentOf`, then one `marked` line appended to the Decision log.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(mark(call).unwrap_or_else(|code| code))
}

fn mark(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let broken = |what: String| Failure::internal(format!("{what} does not read")).answer(json);
    let moment = call.arg("moment");
    let dir = crate::profile::context::path_of(call, "decisionLog");
    let none = Filter {
        since: None,
        session: None,
        project: None,
    };
    let entries = crate::decisions::log::read(Path::new(&dir), &none)
        .ok_or_else(|| broken(format!("the Decision log in {dir}")))?;
    let line = entries.iter().find(|e| {
        e.is_decision()
            && e.text("id") == Some(&crate::shared::formats::js_json::hold(moment))
            && e.fields.get("changed") == Some(&Value::Bool(true))
    });
    let (session, project) = match line {
        // The line itself: a field it lacks stays out of the new line, as JSON drops undefined.
        Some(e) => (
            e.fields.get("session").cloned(),
            e.fields.get("project").cloned(),
        ),
        None => {
            let config = crate::profile::config::loaded(call)?;
            let vault = Path::new(config["vault"].as_str().unwrap_or_default());
            let named = format!("-{moment}.md");
            let receipts = vault.join("receipts").display().to_string();
            let file = crate::receipts::store::files(vault)
                .ok_or_else(|| broken(receipts))?
                .into_iter()
                .find(|p| p.ends_with(&named));
            let receipt = match file {
                Some(path) => Some(
                    crate::receipts::store::read(vault, &path)
                        .ok_or_else(|| broken(format!("receipt {path}")))?,
                ),
                None => None,
            };
            // A receipt is a Moment only when it wrote notes to the vault.
            let wrote = match &receipt {
                Some(r) => !written_notes(r)
                    .ok_or_else(|| broken(format!("receipt {}", r.path)))?
                    .is_empty(),
                None => false,
            };
            let (Some(r), true) = (receipt, wrote) else {
                let message = format!("no Moment with id {moment}; see mesa impact --json");
                return Err(fail(json, "not_found", &message));
            };
            let field = |k: &str| Some(r.fields.get(k).cloned().unwrap_or(Value::Null));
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
    for (k, v) in [("session", session), ("project", project)] {
        if let Some(v) = v {
            line.insert(k.into(), v);
        }
    }
    line.insert("status".into(), json!("marked"));
    line.insert("moment".into(), json!(moment));
    line.insert("mark".into(), mark.clone());
    crate::decisions::log::append(Path::new(&dir), line);
    let text = if undo {
        format!("cleared the mark on {moment}")
    } else {
        format!("marked {moment} not right")
    };
    Ok(say_data(
        json,
        &json!({"moment": moment, "mark": mark}),
        &text,
    ))
}
