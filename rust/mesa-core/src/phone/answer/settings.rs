//! A live Structured session's picker uses the same controls and confirmations as desktop.

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::phone::serve::rows::Kept;

pub(super) fn supported(row: &Value) -> bool {
    row["kind"] == "interactive"
        && row["view"] == "structured"
        && row["alive"] == true
        && row["endedAt"].is_null()
        && row["archivedAt"].is_null()
        && row["agent"]
            .as_str()
            .and_then(crate::agents::command::binary)
            .is_some()
}

pub(super) fn answer(call: &Call, kept: &Kept, asked: &Value) -> Result<Value, String> {
    let id = asked["id"].as_str().unwrap_or_default();
    if !supported(&super::managed_row(call, kept, id)?) {
        return Err("Model and effort need a live session in Chat view on the Mac.".into());
    }
    let mut controls = super::command(call, &["sessions", "controls"], &[id])?;
    if asked["method"] == "set-settings" {
        // An effort belongs to the current model. Recheck against the agent's newest list
        // before forwarding a selection, even if its CLI also accepts free-form names.
        let model = asked["model"].as_str();
        let (options, choice) = match model {
            Some(name) => ("models", name),
            None => ("efforts", asked["effort"].as_str().unwrap_or_default()),
        };
        if !controls[options]
            .as_array()
            .is_some_and(|list| list.iter().any(|v| v == choice))
        {
            return Err("That choice is no longer available. Reopen the picker.".into());
        }
        controls = if model.is_some() {
            super::command(call, &["sessions", "model"], &[id, choice])?
        } else {
            super::run(call, &["sessions", "model"], &[id], &[("effort", choice)])
                .map_err(|e| crate::sessions::host::client::js_string(&e["message"]))?
        };
    }
    // Leave permission modes, usage reports and limits on the Mac.
    let fields = controls
        .as_object_mut()
        .ok_or("Could not read model and effort.")?;
    fields.retain(|key, _| {
        matches!(
            key.as_str(),
            "agent"
                | "model"
                | "effort"
                | "effortQueued"
                | "models"
                | "efforts"
                | "modelLabels"
                | "defaultModel"
        )
    });
    Ok(controls)
}
