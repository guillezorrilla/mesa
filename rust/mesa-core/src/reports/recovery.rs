//! An interrupted child report stays in its ledger. The recipient can inspect and dismiss it
//! through the same queue actions as a message, without answering any open question.
use crate::cli::dispatch::Call;
use crate::profile::context;
use crate::reports::{ledger, prompt};
use crate::sessions::input::handoff::UNCERTAIN;
use serde_json::{Value, json};
use std::path::Path;

pub(crate) fn uncertain(call: &Call) -> Vec<Value> {
    let file = context::path_of(call, "reports");
    let Some(Ok(Some(state))) = ledger::read(Path::new(&file)) else {
        return Vec::new();
    };
    state["pending"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["uncertain"] == true)
        .filter_map(|r| {
            let text = prompt::prompt(std::slice::from_ref(r))?;
            let id = format!("r-{}", r["id"].as_str()?);
            Some(
                json!({"session":r["parent"], "id":id,"from":"terminal","at":r["at"],
                "text":text,"uncertain":true,"error":UNCERTAIN}),
            )
        })
        .collect()
}

pub(crate) fn dismiss(
    call: &Call,
    id: &str,
    visible: impl Fn(&Value) -> bool,
) -> Result<bool, String> {
    let file = context::path_of(call, "reports");
    ledger::change(Path::new(&file), |mut state| {
        let pending = state["pending"].as_array_mut()?;
        let before = pending.len();
        pending.retain(|r| r["id"] != id || r["uncertain"] != true || !visible(&r["parent"]));
        let removed = pending.len() != before;
        Some((state, removed))
    })
    .ok_or_else(|| "could not update child reports".to_owned())?
}
