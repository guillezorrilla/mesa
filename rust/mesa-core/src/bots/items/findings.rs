//! A finding records evidence for the person. It is independent of what a bot may do.

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::tasks::{activity, file::is_open};

pub(super) fn next(item: &mut Value, text: &str) -> Result<(), Failure> {
    item["nextStep"] = json!(super::checked(text, "the suggested next step", 1000)?);
    if item.get("itemKind").is_none() {
        item["itemKind"] = json!("finding");
    }
    Ok(())
}

pub(super) fn kind(item: &mut Value, value: &str) -> Result<(), Failure> {
    if !is_open(item) || !matches!(value, "finding" | "planned") {
        return Err(Failure::usage(
            "set kind to finding or planned on an open item",
        ));
    }
    item["itemKind"] = json!(value);
    Ok(())
}

/// Older monitors shared Home. Match the send immediately preceding creation to a
/// recorded monitor delivery, never to a bot's current permissions or rules.
pub(super) fn recognize(
    call: &Call,
    crew: &Crew,
    tasks: &mut [Value],
    wanted: impl Fn(&Value) -> bool,
) {
    let mut ledger = None;
    for item in tasks
        .iter_mut()
        .filter(|t| activity::is_item(t) && wanted(t) && t.get("itemKind").is_none())
    {
        let Some(author) = activity::entries(item)
            .iter()
            .find(|e| e["kind"] == "added")
            .and_then(|e| e["by"].as_str())
            .and_then(|id| crew.record(id))
        else {
            continue;
        };
        if crew::is_check(author) {
            item["itemKind"] = json!("finding");
            continue;
        }
        if !crew::is_home(author) || item["deps"].as_array().is_some_and(|v| !v.is_empty()) {
            continue;
        }
        let created = item["createdAt"].as_str().unwrap_or_default();
        let Some(at) = author["events"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .filter(|e| e["type"] == "send")
            .filter_map(|e| e["at"].as_str())
            .find(|at| *at <= created)
        else {
            continue;
        };
        // Missing history must not prevent reading or closing an item.
        let runs = ledger.get_or_insert_with(|| {
            let file = crate::profile::context::path_of(call, "automationState");
            crate::automations::scheduler::run_ledger(std::path::Path::new(&file))
                .and_then(|mut state| state.shift_remove("runs"))
                .unwrap_or_default()
        });
        if runs.as_array().into_iter().flatten().any(|run| {
            run["result"]["session"] == author["id"]
                && run["rule"]["monitor"].is_object()
                && run["result"]["at"]
                    .as_str()
                    .is_some_and(|start| start <= at)
                && run["endedAt"].as_str().is_some_and(|end| at <= end)
        }) {
            item["itemKind"] = json!("finding");
        }
    }
}
