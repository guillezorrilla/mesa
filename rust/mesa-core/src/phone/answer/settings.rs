//! Chat changes live controls. A Terminal model change explicitly resumes the conversation.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::phone::serve::rows::Kept;

pub(super) fn capability(row: &Value) -> Option<&'static str> {
    if !super::interactive_agent(row) || row["alive"] != true {
        return None;
    }
    if row["view"] == "structured" {
        return Some("settings");
    }
    (row["background"].is_null()
        && row["sleeping"].is_null()
        && row["agentSessionId"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
        && row["backgroundId"].is_null()
        && (row["view"].is_null() || row["view"] == "terminal"))
        .then_some("terminalModel")
}

fn terminal(call: &Call, row: &Value, asked: &Value) -> Result<Value, String> {
    let agent = row["agent"].as_str().ok_or("No agent.")?;
    let choices = crate::agents::models::choices(agent);
    if choices.is_empty() {
        return Err("No models are available for this agent.".into());
    }
    let mut models = Vec::new();
    let mut labels = serde_json::Map::new();
    let started =
        crate::sessions::host::mode_kept::started_at(row.as_object().ok_or("No session.")?);
    let mut current = row["context"]["model"]
        .as_str()
        .filter(|_| {
            row["context"]["at"]
                .as_str()
                .is_some_and(|at| at >= started)
        })
        .or(row["model"].as_str());
    for choice in &choices {
        if current == Some(choice.resolved.as_str()) {
            current = Some(&choice.id);
        }
        models.push(choice.id.as_str());
        labels.insert(choice.id.clone(), json!(choice.name));
    }
    if asked["method"] == "restart-model" {
        let model = asked["model"].as_str().ok_or("Choose a model.")?;
        if !models.contains(&model) {
            return Err("That model is no longer available. Reopen the picker.".into());
        }
        if asked["since"] != row["lastState"]["at"] || current == Some(model) {
            return Err("This session changed. Refresh its controls.".into());
        }
        crate::sessions::start::switch_view::restart_model(call, row, model)
            .map_err(|failure| failure.message)?;
        current = Some(model);
    }
    let mut result =
        json!({"agent":agent,"models":models,"modelLabels":labels,"efforts":[],"terminal":true});
    if let Some(model) = current {
        result["model"] = json!(model);
    }
    Ok(result)
}

pub(super) fn answer(call: &Call, kept: &Kept, asked: &Value) -> Result<Value, String> {
    let id = asked["id"].as_str().unwrap_or_default();
    let row = super::managed_row(call, kept, id)?;
    match capability(&row) {
        Some("terminalModel") if asked["method"] != "set-settings" => {
            return terminal(call, &row, asked);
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
