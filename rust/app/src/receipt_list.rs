//! `receipts` and `receipts show` (receipts/service.ts, store.ts): the newest receipts, or one by
//! id, read through receipts.rs. A --limit, --type or --kind, a receipt receipts.rs leaves to the
//! original, and `receipts show`'s text (the receipt as YAML) go to the original.

use std::process::ExitCode;

use serde_json::Value;

use crate::dispatch::Call;
use crate::output::{fail, say_data};

/// store.ts DEFAULT_RECEIPT_LIMIT.
const LIMIT: usize = 20;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    if ["limit", "type", "kind"]
        .iter()
        .any(|f| call.values.given(f))
    {
        return None;
    }
    let config = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let vault = std::path::Path::new(config["vault"].as_str()?);
    let files = crate::receipts::files(vault)?;
    if call.name == "receipts show" {
        let id = call.one("id")?;
        let Some(file) = files
            .iter()
            .find(|path| path.ends_with(&format!("-{id}.md")))
        else {
            let message = format!("no receipt with id {id}; see mesa receipts");
            return Some(fail(json, "not_found", &message));
        };
        if !json {
            return None;
        }
        let entry = crate::receipts::entry(&crate::receipts::read(vault, file)?)?;
        return Some(say_data(json, &entry, ""));
    }
    let (session, project) = (call.values.value("session"), call.values.value("project"));
    let mut found = Vec::new();
    for file in &files {
        if found.len() >= LIMIT {
            break;
        }
        let r = crate::receipts::read(vault, file)?;
        let field = |name: &str| r.fields.get(name).and_then(Value::as_str);
        if session.is_some_and(|s| field("session") != Some(s))
            || project.is_some_and(|p| field("project") != Some(p))
        {
            continue;
        }
        found.push(r);
    }
    let entries: Vec<Value> = found
        .iter()
        .map(crate::receipts::entry)
        .collect::<Option<_>>()?;
    let text = if found.is_empty() {
        "no receipts yet".to_string()
    } else {
        let rows: Vec<Vec<&str>> = found
            .iter()
            .map(|r| {
                let field = |name: &str| r.fields.get(name).and_then(Value::as_str).unwrap_or("");
                vec![
                    field("started"),
                    field("type"),
                    field("status"),
                    field("id"),
                    r.summary.as_str(),
                ]
            })
            .collect();
        crate::columns::columns(&rows).join("\n")
    };
    Some(say_data(json, &Value::Array(entries), &text))
}
