//! Terminal agents have no live model control. Resume the same conversation only after confirmation.
use super::launch::Ctx;
use crate::agents::command as agents;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::hooks::signals;
use serde_json::{Map, Value, json};
use std::path::Path;

pub(crate) fn eligible(row: &Value) -> bool {
    row["kind"] == "interactive"
        && row["alive"] == true
        && row["conversation"] == true
        && row["endedAt"].is_null()
        && row["archivedAt"].is_null()
        && row["background"].is_null()
        && row["sleeping"].is_null()
        && row["agentSessionId"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
        && row["backgroundId"].is_null()
        && (row["view"].is_null() || row["view"] == "terminal")
}

pub(crate) fn change(call: &Call, since: &str) -> Result<Value, Failure> {
    let id = call.arg("session");
    let model = call
        .one("model")
        .filter(|_| !call.values.given("effort"))
        .ok_or_else(|| Failure::usage("Choose a model without --effort for a Terminal restart."))?;
    let row = crate::sessions::board::look::states(call)
        .ok_or_else(|| Failure::internal("Cannot read the session board."))?
        .map_err(|e| Failure::new(e.code, e.message))?
        .into_iter()
        .find(|r| r["id"] == id && r["managed"] == true && eligible(r))
        .ok_or_else(|| {
            Failure::usage("This session has no live Terminal conversation to resume.")
        })?;
    controls(call, &row, Some((model, since)))
}

// Hook events can move ahead of the board while the session is marked as switching.
pub(super) fn check_live(
    call: &Call,
    record: &Map<String, Value>,
    stopping: bool,
) -> Result<(), Failure> {
    let unreadable = || Failure::internal("Cannot check the active conversation.");
    let id = record["id"].as_str().ok_or_else(unreadable)?;
    let dir = crate::profile::context::path(call, "events").ok_or_else(unreadable)?;
    let events = signals::read(Path::new(&dir), id).ok_or_else(unreadable)?;
    if crate::sessions::native::identity::conflicts(call, record, &events) != Some((false, false)) {
        return Err(Failure::usage(
            "The active conversation may have changed. Reopen it through Mesa.",
        ));
    }
    if stopping {
        let since = record["lastState"]["at"].as_str().ok_or_else(unreadable)?;
        let agent = record["agent"].as_str().ok_or_else(unreadable)?;
        let latest = signals::state_event(agent, &events).ok_or_else(unreadable)?;
        if latest.is_some_and(|e| {
            e["at"].as_str().is_some_and(|at| at > since) && e["event"] != "SessionStart"
        }) || record["events"].as_array().is_some_and(|log| {
            log.iter()
                .any(|e| e["type"] == "send" && e["at"].as_str().is_some_and(|at| at > since))
        }) || crate::sessions::input::queue::listed(call)
            .map_err(Failure::internal)?
            .iter()
            .any(|m| m["session"] == id)
        {
            return Err(Failure::usage(
                "The session received new activity. Wait for it to finish.",
            ));
        }
    }
    Ok(())
}

pub(crate) fn controls(
    call: &Call,
    row: &Value,
    restart: Option<(&str, &str)>,
) -> Result<Value, Failure> {
    let record = row
        .as_object()
        .ok_or_else(|| Failure::usage("No session."))?;
    check_live(call, record, false)?;
    let agent = row["agent"]
        .as_str()
        .ok_or_else(|| Failure::usage("No agent."))?;
    let choices = crate::agents::models::choices(agent);
    if choices.is_empty() {
        return Err(Failure::usage("No models are available for this agent."));
    }
    let mut models = Vec::new();
    let mut labels = serde_json::Map::new();
    let started = crate::sessions::host::mode_kept::started_at(record)
        .max(row["startedAt"].as_str().unwrap_or_default());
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
    if let Some((model, since)) = restart {
        if !models.contains(&model) {
            return Err(Failure::usage(
                "That model is no longer available. Reopen the picker.",
            ));
        }
        if row["lastState"]["at"] != since || current == Some(model) {
            return Err(Failure::usage(
                "This session changed. Refresh its controls.",
            ));
        }
        restart_model(call, row, model)?;
        current = Some(model);
    }
    let mut result =
        json!({"agent":agent,"models":models,"modelLabels":labels,"efforts":[],"terminal":true});
    if let Some(model) = current {
        result["model"] = json!(model);
    }
    Ok(result)
}

/// Resume only the same idle Terminal conversation the person confirmed.
fn restart_model(call: &Call, row: &Value, model: &str) -> Result<(), Failure> {
    let ctx = Ctx::new(call, crate::profile::config::opened(call)?)
        .ok_or_else(|| Failure::internal("cannot find mesa's own path or HOME"))?;
    let id = row["id"].as_str().unwrap_or_default();
    let found = crate::sessions::record::store::record(Path::new(&ctx.sessions), id)?;
    if found.get("agent") != row.get("agent")
        || found.get("kind").is_none_or(|k| k != "interactive")
        || found.get("agentSessionId") != row.get("agentSessionId")
        || found.get("view").is_some_and(|v| v != "terminal")
        || found.contains_key("archivedAt")
        || found.contains_key("backgroundId")
        || row["lastState"]["state"] != "idle"
        || found
            .get("lastState")
            .is_none_or(|state| state["state"] != "idle" || state["at"] != row["lastState"]["at"])
    {
        return Err(Failure::usage(
            "Wait for the Terminal session to be idle and refresh its controls.",
        ));
    }
    if let Some(why) =
        agents::session_model_refusal(row["agent"].as_str().unwrap_or_default(), Some(model), None)
    {
        return Err(Failure::usage(why));
    }
    if let Some(why) = super::open::probe(&ctx, row["agent"].as_str().unwrap_or_default()) {
        return Err(why);
    }
    super::switch_view::switch(call, &ctx, found, "terminal", false, Some(model)).map(|_| ())
}
