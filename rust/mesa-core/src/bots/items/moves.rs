//! An item moved between its states: into the open groups, or to an end.

use serde_json::{Value, json};

use super::{findings, label, outcome};
use crate::cli::output::Failure;
use crate::tasks::file::{is_closed, is_open, retried};

/// Refuses to move an item under the worker that is on it.
pub(super) fn free(item: &Value) -> Result<(), Failure> {
    if item["state"] != "queued" && (item["state"] != "running" || item.get("startedAt").is_none())
    {
        return Ok(());
    }
    let worker = item["worker"].as_str().unwrap_or("<worker>");
    Err(Failure::usage(format!(
        "{} has a worker on it; stop it first: mesa stop {worker}",
        label(item)
    )))
}

pub(super) fn close(item: &mut Value, state: &str, reason: Option<String>) {
    item["state"] = json!(state);
    if let Some(task) = item.as_object_mut() {
        task.shift_remove("reason");
        task.shift_remove("outcome");
        task.shift_remove("duplicateOf");
    }
    if let Some(reason) = reason {
        item["reason"] = json!(reason);
    }
}

pub(super) fn move_to(item: &mut Value, gates: &[Value], state: &str) -> Result<(), Failure> {
    free(item)?;
    if item["state"] != state {
        outcome::may_return(item)?;
    }
    match state {
        "pending" if is_open(item) => {}
        "pending" => {
            *item = retried(item.clone());
        }
        "running" if item["state"] == "running" => {}
        "running" => {
            let id = item["id"].as_str().unwrap_or_default();
            crate::tasks::start::claimable(std::slice::from_ref(item), gates, id)?;
            item["state"] = json!("running");
        }
        "succeeded" | "failed" | "cancelled" if item["state"] == state => {}
        "succeeded" | "failed" | "cancelled" => close(item, state, None),
        _ => {
            let message =
                format!("a state is pending, running, succeeded, failed or cancelled, not {state}");
            return Err(Failure::usage(message));
        }
    }
    Ok(())
}

/// `mesa bots items move`: the open item in another of the open groups. An end is `close`'s to give.
pub(super) fn sort_to(item: &mut Value, gates: &[Value], to: &str) -> Result<(), Failure> {
    if is_closed(item) {
        return Err(Failure::usage(format!(
            "{} is closed; open it again to move it: mesa bots items reopen {}",
            label(item),
            item["number"]
        )));
    }
    match to {
        "running" => move_to(item, gates, to),
        "planned" | "finding" => {
            move_to(item, gates, "pending")?;
            findings::kind(item, to)
        }
        _ => Err(Failure::usage(format!(
            "move to planned, finding or running, not {to}"
        ))),
    }
}
