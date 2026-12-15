//! `receipts` and `receipts show` (receipts/service.ts, store.ts): the newest receipts, or one by
//! id, read through receipts/store.rs.

use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data, usage_error};

/// store.ts DEFAULT_RECEIPT_LIMIT.
const LIMIT: usize = 20;
/// vault/receipt-file.ts RECEIPT_TYPES (receipts/store.rs keeps its copy private).
const TYPES: [&str; 4] = ["session", "skill", "decision", "action"];
/// receipts/policy.ts RECORD_KINDS (receipts/store.rs keeps its copy private).
const KINDS: [&str; 11] = [
    "decision",
    "guardrail",
    "vault-change",
    "connection",
    "refresh",
    "automation",
    "capture",
    "merge",
    "phone",
    "answer",
    "worktree-cleanup",
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(run(call).unwrap_or_else(|code| code))
}

/// The command's answer, or the error that ends it.
fn run(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    // The CLI's wholeNumber, before the service opens the profile.
    let limit = match call.values.value("limit") {
        Some(value) => match crate::sessions::record::lookups::whole(value) {
            Some(n) => Some(n),
            None => {
                let message = format!("--limit must be a whole number, not {value}");
                return Ok(usage_error(json, &message));
            }
        },
        None => None,
    };
    let (kind, of_type) = (call.values.value("kind"), call.values.value("type"));
    if call.name == "receipts" {
        if limit == Some(0) {
            let message = "the limit must be a positive whole number, not 0";
            return Ok(usage_error(json, message));
        }
        if let Some(t) = of_type.filter(|t| !TYPES.contains(t)) {
            let message = format!("a receipt's type is one of {}, not {t}", TYPES.join(", "));
            return Ok(usage_error(json, &message));
        }
        if let Some(k) = kind.filter(|k| !KINDS.contains(k)) {
            let message = format!("a receipt's kind is one of {}, not {k}", KINDS.join(", "));
            return Ok(usage_error(json, &message));
        }
    }
    let config = crate::profile::config::loaded(call)?;
    let vault = Path::new(config["vault"].as_str().unwrap_or_default());
    let files = crate::receipts::store::files(vault).ok_or_else(|| {
        let message = format!(
            "{} does not read as receipts",
            vault.join("receipts").display()
        );
        fail(json, "internal", &message)
    })?;
    // readReceipt: a receipt ReceiptSchema refuses is parseWith's invalid_config.
    let read = |file: &str| {
        let r = crate::receipts::store::read(vault, file).ok_or_else(|| {
            let message = format!("{} is not a valid receipt", vault.join(file).display());
            fail(json, "invalid_config", &message)
        })?;
        let entry = crate::receipts::store::entry(&r).ok_or_else(|| {
            let message = format!(
                "{} has a field JSON cannot order",
                vault.join(file).display()
            );
            Failure::internal(message).answer(json)
        })?;
        Ok::<_, ExitCode>((r, entry))
    };
    if call.name == "receipts show" {
        let id = call.arg("id");
        let Some(file) = files
            .iter()
            .find(|path| path.ends_with(&format!("-{id}.md")))
        else {
            let message = format!("no receipt with id {id}; see mesa receipts");
            return Ok(fail(json, "not_found", &message));
        };
        let (r, entry) = read(file)?;
        let yaml = crate::shared::yaml::write(&entry["receipt"], None);
        let text = format!("{}\n\n{}\n\n{}", r.path, yaml.trim_end(), r.body.trim_end());
        return Ok(say_data(json, &entry, &text));
    }
    let (session, project) = (call.values.value("session"), call.values.value("project"));
    let limit = limit.map_or(LIMIT, |n| usize::try_from(n).unwrap_or(usize::MAX));
    let mut found = Vec::new();
    for file in &files {
        if found.len() >= limit {
            break;
        }
        // The type is read from the file's name: <stamp>-<type>-<ULID>.md.
        let name = file.rsplit('/').next().unwrap_or_default();
        let typed = name.get(17..).and_then(|rest| rest.split('-').next());
        if of_type.is_some_and(|t| typed != Some(t)) {
            continue;
        }
        let (r, entry) = read(file)?;
        let field = |name: &str| r.fields.get(name).and_then(Value::as_str);
        if session.is_some_and(|s| field("session") != Some(s))
            || project.is_some_and(|p| field("project") != Some(p))
            || kind.is_some_and(|k| r.kind.as_deref() != Some(k))
        {
            continue;
        }
        found.push((r, entry));
    }
    let text = if found.is_empty() {
        "no receipts yet".to_string()
    } else {
        let rows: Vec<Vec<&str>> = found
            .iter()
            .map(|(r, _)| {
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
        crate::cli::columns::columns(&rows).join("\n")
    };
    let entries = found.into_iter().map(|(_, entry)| entry).collect();
    Ok(say_data(json, &Value::Array(entries), &text))
}
