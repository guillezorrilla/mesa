//! A `pr` run's event told to the unended session already on the pull request's branch, as PR
//! event delivery tells it.

use serde_json::{Map, Value, json};

use crate::automations::action::{Done, quiet_failure};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The failure code of a run that waits for the session holding its branch to be idle.
pub const WAITING: &str = "waiting";

/// A `pr` run's event typed into the unended session holding `branch` of `project`, as PR event
/// delivery would: only while it is idle, with a decision receipt of the board's placement; a
/// `WAITING` failure while it is not. `Some(None)` when no session holds it.
pub fn to_holder(
    call: &Call,
    config: &Value,
    run: &Value,
    project: &str,
    branch: &str,
    text: &str,
) -> Option<Option<Done>> {
    if crate::sessions::board::list::empty(call).is_some() {
        return Some(None);
    }
    let rows = match crate::sessions::board::look::rows(call, "delivery")? {
        Ok(rows) => rows,
        Err(failed) => return Some(Some(Err(Failure::from(failed)))),
    };
    let holds = |r: &Value| {
        !r.as_object()
            .is_some_and(crate::sessions::start::open::is_over)
            && crate::sessions::record::holders::held(r)
                .iter()
                .any(|(p, w)| p == project && w["branch"] == branch)
    };
    let Some(row) = rows.iter().find(|r| holds(r)) else {
        return Some(None);
    };
    let id = row["id"].as_str()?;
    let threshold = config["decisions"]["threshold"]
        .as_f64()
        .unwrap_or_default();
    let not_typed = |why: String| {
        let message = format!("session {id} holds {branch} and was not told: {why}");
        Some(Some(Err(Failure::internal(message))))
    };
    let placement = match crate::sessions::input::idle_delivery::idle_placement(row, threshold) {
        None => return not_typed("it has no state".to_owned()),
        // A holder mid-turn waits, as PR events do: the run stays queued for a later tick.
        Some(Err(waiting)) => {
            let text = |k: &str| waiting.get(k).and_then(Value::as_str).map(str::to_owned);
            let state = text("state").unwrap_or_default();
            let why = text("reason").unwrap_or(format!("it is {state}"));
            let message = format!("waiting for session {id}, which holds {branch}: {why}");
            return Some(Some(Err(Failure::new(WAITING, message))));
        }
        Some(Ok(placement)) => placement,
    };
    let trigger = &run["trigger"];
    let what = crate::sessions::input::idle_delivery::What {
        summary: format!("Forwarded PR event to session {id}"),
        inputs: json!({"session": id, "events": [trigger["value"]], "pullRequests": [trigger["prUrl"]],
            "automation": {"rule": run["rule"]["name"], "run": run["id"]}}),
        prompt: text.to_owned(),
        outputs: Map::new(),
    };
    let delivered = crate::cli::output::quietly(|| {
        crate::sessions::input::idle_delivery::deliver_idle(call, row, &placement, what)
    });
    let Some(d) = delivered else {
        return Some(Some(Err(quiet_failure())));
    };
    if !matches!(
        d.get("status").and_then(Value::as_str),
        Some("delivered" | "queued")
    ) {
        let why = d.get("reason").and_then(Value::as_str);
        return not_typed(why.unwrap_or("the send failed").to_owned());
    }
    let warning = d.get("warning").and_then(Value::as_str).map(str::to_owned);
    Some(Some(Ok((
        json!({"session": id, "receipt": d.get("receipt"), "told": true}),
        warning,
    ))))
}
