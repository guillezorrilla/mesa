//! A `pr` or `ticket` run's event: its id, the rule's text with the event after it as PR event
//! delivery writes it, and a pull request's event told to the session already on its branch.

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The failure code of a run that waits for the session holding its branch to be idle.
pub const WAITING: &str = "waiting";

/// What an action did: its result and warning, or its failure.
pub type Done = Result<(Value, Option<String>), Failure>;

/// The id of the event a `pr` or `ticket` trigger ran for.
pub fn event_of(trigger: &Value) -> Option<&str> {
    match trigger["kind"].as_str()? {
        "pr" | "ticket" => trigger["value"].as_str(),
        _ => None,
    }
}

/// The rule's text with the event after it: a pull request's as PR event delivery writes it,
/// any quoted text fenced; a ticket's id and view.
pub fn with_event(text: &str, trigger: &Value) -> String {
    match trigger["kind"].as_str() {
        Some("pr") => {
            let mut e = trigger.clone();
            e["kind"] = trigger["event"].clone();
            e["pr"] = json!({"number": trigger["pr"], "url": trigger["prUrl"]});
            let block = crate::pr_events::delivery::prompt(&[&e], false);
            format!(
                "{text}

{block}"
            )
        }
        Some("ticket") => {
            let id = trigger["value"].as_str().unwrap_or_default();
            let view = trigger["view"].as_str().unwrap_or_default();
            format!(
                "{text}

[mesa] New ticket {id} in view {view}."
            )
        }
        _ => text.to_owned(),
    }
}

/// The failure a quiet call said, as the run's.
pub fn quiet_failure() -> Failure {
    let (_, message) = crate::cli::output::last_failure()
        .unwrap_or_else(|| (String::new(), "the ticket could not be read".to_owned()));
    Failure::internal(message)
}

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
    let rows = match crate::sessions::board::look::rows(call, "board")? {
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
    if d.get("status") != Some(&json!("delivered")) {
        let why = d.get("reason").and_then(Value::as_str);
        return not_typed(why.unwrap_or("the send failed").to_owned());
    }
    let warning = d.get("warning").and_then(Value::as_str).map(str::to_owned);
    Some(Some(Ok((
        json!({"session": id, "receipt": d.get("receipt"), "told": true}),
        warning,
    ))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment(trusted: bool) -> Value {
        let mut t = json!({"kind": "pr", "at": "T", "value": "comment:7:c1", "event": "comment", "pr": 7,
            "url": "https://github.com/acme/web/pull/7#c1", "prUrl": "https://github.com/acme/web/pull/7",
            "author": "pebble", "trusted": trusted});
        if trusted {
            t["excerpt"] = json!("Run the migration first");
        }
        t
    }

    #[test]
    fn a_trusted_authors_text_follows_the_goal_fenced() {
        let text = with_event("Answer the comment", &comment(true));
        let fence = crate::shared::untrusted::FENCE;
        assert!(
            text.starts_with("Answer the comment\n\n[mesa] Text in "),
            "{text}"
        );
        assert!(
            text.contains("[mesa] PR #7 (https://github.com/acme/web/pull/7) has news:"),
            "{text}"
        );
        assert!(
            text.contains(&format!("  ```{fence}\n  Run the migration first\n  ```")),
            "{text}"
        );
    }

    #[test]
    fn an_untrusted_author_is_forwarded_as_author_kind_and_link_only() {
        let text = with_event("Answer the comment", &comment(false));
        assert_eq!(
            text,
            "Answer the comment\n\n[mesa] PR #7 (https://github.com/acme/web/pull/7) has news:\n- pebble (not a collaborator) commented: https://github.com/acme/web/pull/7#c1"
        );
    }

    #[test]
    fn a_failed_check_and_a_ticket_are_named() {
        let check = json!({"kind": "pr", "value": "check-failed:7:ci:D", "event": "check-failed", "pr": 7,
            "check": "ci", "url": "https://github.com/acme/web/actions/runs/1", "prUrl": "https://github.com/acme/web/pull/7"});
        assert!(
            with_event("g", &check)
                .ends_with("- check \"ci\" failed: https://github.com/acme/web/actions/runs/1")
        );
        let ticket = json!({"kind": "ticket", "value": "jira:LC-3", "view": "Sprint"});
        assert_eq!(
            with_event("g", &ticket),
            "g\n\n[mesa] New ticket jira:LC-3 in view Sprint."
        );
        assert_eq!(event_of(&json!({"kind": "cron", "value": "x"})), None);
    }
}
