//! A person's choice, against the preview still pending under the vault lock.
use super::{citation, reviews, supersede};
use crate::cli::{dispatch::Call, output::Failure};
use crate::vault::save::{record_change, write_note};
use serde_json::{Value, json};
use std::{fs, path::Path, process::ExitCode};

pub(crate) fn pending(vault: &str, id: &str) -> Result<Value, Failure> {
    crate::profile::context::person_only("Reviewing a decision")?;
    reviews(vault, None)?
        .into_iter()
        .find(|r| r["id"] == id || r["preview"] == id)
        .ok_or_else(|| {
            Failure::new(
                "conflict",
                "This review changed or was already handled. Look again.",
            )
        })
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    if let Err(code) = crate::vault::save::writable(call.json) {
        return Some(code);
    }
    Some(run(call).unwrap_or_else(|f| f.answer(call.json)))
}

fn run(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Reviewing a decision")?;
    let config = crate::profile::config::opened(call)?;
    let root = config["vault"].as_str().unwrap_or_default();
    let vault = Path::new(root);
    crate::vault::daily::log_failure(vault)?;
    crate::vault::lock::with_vault_lock(vault, || {
        let review = if call.name == "vault cite" {
            Value::Null
        } else {
            pending(root, call.arg("id"))?
        };
        let paths = if review.is_null() {
            vec![call.arg("note")]
        } else if call.arg("action") == "supersede" {
            ["path", "other"]
                .into_iter()
                .filter_map(|k| review[k].as_str())
                .collect()
        } else {
            Vec::new()
        };
        with_receipt(vault, &paths, |written| {
            apply(call, vault, &review, written)
        })
    })?
}

/// Review writes are small. Keep the original bytes under the same lock until the receipt lands.
pub(crate) fn with_receipt(
    vault: &Path,
    paths: &[&str],
    write: impl FnOnce(&mut dyn FnMut(&str)) -> Result<ExitCode, Failure>,
) -> Result<ExitCode, Failure> {
    if crate::receipts::write::accepts_mesa_writes(vault) != Some(true) {
        return Err(Failure::new("invalid_config", "Run mesa vault init first"));
    }
    let mut originals = Vec::new();
    for path in paths {
        let file = vault.join(path);
        let bytes = match crate::vault::save::scope(&vault.to_string_lossy(), path) {
            Some(Ok(true)) => Some(
                fs::read(&file).map_err(|_| Failure::internal(format!("Cannot read {path}")))?,
            ),
            Some(Ok(false)) => None,
            _ => return Err(Failure::usage("Choose a plain vault file")),
        };
        originals.push((file, bytes));
    }
    fs::OpenOptions::new()
        .append(true)
        .open(vault.join("log.md"))
        .map_err(|_| Failure::internal("Cannot append to the vault log"))?;
    // Never undo a refusal or an intervening editor's save.
    let mut written = std::collections::HashMap::new();
    let result = write(&mut |path| {
        let file = vault.join(path);
        if let Ok(bytes) = fs::read(&file) {
            written.insert(file, bytes);
        }
    });
    if result.is_err() {
        for (file, bytes) in originals {
            let Some(expected) = written.get(&file) else {
                continue;
            };
            if fs::read(&file).ok().as_ref() != Some(expected) || bytes.as_ref() == Some(expected) {
                continue;
            }
            match bytes {
                Some(bytes) => crate::shared::state::written(&file, &bytes, 0o666)?,
                None => fs::remove_file(&file).map_err(|e| {
                    Failure::internal(format!("Cannot undo {}: {e}", file.display()))
                })?,
            }
        }
    }
    result
}

pub(crate) fn evidence(review: &Value) -> Value {
    json!({
        "review": review["id"], "decision": review["path"], "other": review["other"],
        "reason": review["reason"], "before": review["before"]["snapshot"],
        "after": review["after"]["snapshot"], "beforeParagraph": review["before"]["paragraph"],
        "afterParagraph": review["after"]["paragraph"]
    })
}

fn apply(
    call: &Call,
    vault: &Path,
    review: &Value,
    written: &mut dyn FnMut(&str),
) -> Result<ExitCode, Failure> {
    let root = &vault.to_string_lossy();
    let now = crate::shared::state::now_ms();
    let (summary, project, outputs) = if call.name == "vault cite" {
        let path = call.arg("note");
        let (project, out) = citation::attach(
            root,
            path,
            call.arg("snapshot"),
            call.arg("paragraph"),
            call.values.value("fingerprint"),
            call.values.value("decision-version"),
        )?;
        written(path);
        (format!("Cited an imported passage in {path}"), project, out)
    } else {
        let path = review["path"].as_str().unwrap_or_default();
        let project = review["project"].as_str().unwrap_or_default();
        let by = call.values.value("by");
        let action = call.arg("action");
        let verb = match (action, by) {
            ("confirm", None) => "Confirmed",
            ("dismiss", None) => "Dismissed",
            ("supersede", Some(by)) => {
                let other = review["other"].as_str().unwrap_or_default();
                if other.is_empty() || (by != path && by != other) {
                    return Err(Failure::usage("Choose one decision from this pair to keep"));
                }
                let older = if by == path { other } else { path };
                let (before, body) = citation::decision(root, by)?;
                let (fields, retire) =
                    supersede::linked(vault, by, Some(&before), before.clone(), Some(older))?;
                write_note(vault, by, Some(&before), fields, &body, now)
                    .inspect(|()| written(by))
                    .and_then(|()| retire?.retire(vault, by, now))
                    .inspect(|()| written(older))
                    .ok_or_else(|| Failure::internal("Could not link the decisions"))?;
                "Resolved"
            }
            _ => {
                return Err(Failure::usage(
                    "Choose confirm, dismiss, or supersede --by <decision>",
                ));
            }
        };
        let mut outputs = evidence(review);
        outputs["action"] = json!(action);
        outputs["by"] = json!(by);
        (
            format!("{verb} source review for {path}"),
            project.to_owned(),
            outputs,
        )
    };
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "vault-change",
        summary: summary.clone(),
        project: Some(project),
        inputs: json!({}),
        outputs: outputs.clone(),
        ..Default::default()
    };
    let recorded = record_change(
        vault,
        &crate::profile::context::current(call),
        &crate::cli::dispatch::args(),
        action,
        now,
    )
    .ok_or_else(|| Failure::internal("Could not record the source review"))?;
    Ok(crate::receipts::write::recorded(
        call.json, outputs, &summary, recorded,
    ))
}
