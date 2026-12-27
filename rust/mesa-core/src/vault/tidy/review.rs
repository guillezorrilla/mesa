//! A person's choice, against the preview still pending under the vault lock.
use super::{citation, scan, supersede};
use crate::cli::{dispatch::Call, output::Failure};
use crate::vault::save::{record_change, write_note};
use serde_json::{Value, json};
use std::{path::Path, process::ExitCode};

pub(crate) fn pending(vault: &str, id: &str) -> Result<Value, Failure> {
    crate::profile::context::person_only("Reviewing a decision")?;
    scan(vault, None)?
        .1
        .into_iter()
        .find(|r| r["id"] == id)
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
    if crate::receipts::write::accepts_mesa_writes(vault) != Some(true) {
        return Err(Failure::new("invalid_config", "Run mesa vault init first"));
    }
    crate::vault::lock::with_vault_lock(vault, || {
        let now = crate::shared::state::now_ms();
        let (summary, project, outputs) = if call.name == "vault cite" {
            let path = call.arg("note");
            let (project, out) =
                citation::attach(root, path, call.arg("snapshot"), call.arg("paragraph"))?;
            (format!("Cited an imported passage in {path}"), project, out)
        } else {
            let review = pending(root, call.arg("id"))?;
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
                        .and_then(|()| retire?.retire(vault, by, now))
                        .ok_or_else(|| Failure::internal("Could not link the decisions"))?;
                    "Resolved"
                }
                _ => {
                    return Err(Failure::usage(
                        "Choose confirm, dismiss, or supersede --by <decision>",
                    ));
                }
            };
            (
                format!("{verb} source review for {path}"),
                project.to_owned(),
                json!({
                    "review": review["id"], "action": action, "target": path, "other": review["other"],
                    "by": by, "reason": review["reason"], "before": review["before"]["snapshot"],
                    "after": review["after"]["snapshot"]
                }),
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
    })?
}
