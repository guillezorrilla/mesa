//! Chat changes live controls. A Terminal model change explicitly resumes the conversation.

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::phone::serve::rows::Kept;

pub(super) fn capability(row: &Value) -> Option<&'static str> {
    if !super::interactive_agent(row) || row["alive"] != true {
        return None;
    }
    if row["view"] == "structured" {
        return Some("settings");
    }
    crate::sessions::start::terminal_model::eligible(row).then_some("terminalModel")
}

pub(super) fn answer(call: &Call, kept: &Kept, asked: &Value) -> Result<Value, String> {
    let id = asked["id"].as_str().unwrap_or_default();
    let row = super::managed_row(call, kept, id)?;
    match capability(&row) {
        Some("terminalModel") if asked["method"] != "set-settings" => {
            if let (Some(model), Some(since)) = (asked["model"].as_str(), asked["since"].as_str())
                && asked["method"] == "restart-model"
            {
                return super::run(
                    call,
                    &["sessions", "model"],
                    &[id, model],
                    &[("restart-since", since)],
                )
                .map_err(|e| crate::sessions::host::client::js_string(&e["message"]));
            }
            return crate::sessions::start::terminal_model::controls(call, &row, None)
                .map_err(|failure| failure.message);
        }
        Some("settings") if asked["method"] != "restart-model" => {}
        _ => {
            return Err(
                "The session changed or is no longer running. Refresh its controls.".into(),
            );
        }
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
