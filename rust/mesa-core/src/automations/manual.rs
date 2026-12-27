//! Run one rule now, without observing other rules or advancing the scheduler's clock.

use std::path::Path;

use serde_json::{Map, Value, json};

use super::{action, rules, scheduler, tick};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::context::path_of;
use crate::shared::state;

pub(crate) struct Plan {
    pub revision: String,
    pub ask: bool,
    pub target: Option<String>,
    waiting: Option<usize>,
}

fn matches(rule: &Value, trigger: &Value) -> bool {
    let text = |k: &str| trigger[k].as_str().filter(|v| !v.is_empty());
    if trigger["refused"] == true || text("value").is_none() {
        return false;
    }
    let event = rule["enabled"] == true && trigger["kind"] == rule["when"];
    match rule["when"].as_str() {
        Some("pr") => event && trigger["event"] == rule["pr"] && trigger["pr"].is_number(),
        Some("ticket") => {
            event
                && text("view").is_some_and(|view| {
                    rule["view"]
                        .as_str()
                        .is_none_or(|v| crate::tickets::views::same(v, view))
                })
        }
        Some("asked") => event && (trigger["pr"].is_number() || text("ticket").is_some()),
        _ => trigger["kind"] == "manual",
    }
}

/// Only a waiting event for this exact definition can be dispatched. Never replay
/// completed work, or let a phone supply a trigger or the text to run.
pub(crate) fn plan(rule: &Value, runs: &[Value]) -> Result<Plan, &'static str> {
    let waiting = runs.iter().rposition(|run| {
        matches!(run["status"].as_str(), Some("pending" | "queued"))
            && run["rule"] == *rule
            && matches(rule, &run["trigger"])
    });
    if waiting.is_none() {
        match rule["when"].as_str().unwrap_or_default() {
            "pr" => return Err("This rule needs a pull request."),
            "ticket" => return Err("This rule needs a ticket."),
            "asked" => return Err("This rule needs a bot request."),
            _ => {}
        }
    }
    let run = waiting.map(|i| &runs[i]);
    let target = run.and_then(|r| {
        let trigger = &r["trigger"];
        if let Some(pr) = trigger.get("pr") {
            return Some(format!("pull request #{pr}"));
        }
        let key = if trigger["kind"] == "ticket" {
            "value"
        } else {
            "ticket"
        };
        trigger[key].as_str().map(|id| format!("ticket {id}"))
    });
    let ask = rule["guardrail"] == "ask" || run.is_some_and(|r| r["status"] == "pending");
    let key = json!([rule, run.map(|r| &r["id"]), ask]);
    let revision = crate::shared::hash::sha256(key.to_string().as_bytes());
    Ok(Plan {
        revision,
        ask,
        target,
        waiting,
    })
}

fn start(
    ledger: &mut Map<String, Value>,
    rule: &Value,
    revision: &str,
    yes: bool,
) -> Result<Value, Failure> {
    let runs = ledger["runs"]
        .as_array()
        .ok_or_else(|| Failure::internal("Missing runs"))?;
    let plan = plan(rule, runs).map_err(Failure::usage)?;
    if plan.revision != revision {
        return Err(Failure::usage(
            "The rule or its event changed. Refresh and try again.",
        ));
    }
    if plan.ask && !yes {
        return Err(Failure::usage("Confirm before running this rule."));
    }
    let now = state::now_ms();
    let at = state::iso(now);
    let id = match plan.waiting {
        Some(i) => runs[i]["id"].as_str().map(str::to_owned),
        None => crate::receipts::write::ulid(now),
    }
    .ok_or_else(|| Failure::internal("Missing automation run ID"))?;
    if ledger.get("stopping") == Some(&json!(true))
        || ledger.contains_key("operation")
        || !matches!(tick::take_worker(ledger, &id), Some(Some(interrupted)) if interrupted.is_empty())
    {
        return Err(Failure::new(
            "locked",
            "The scheduler is busy. Try again shortly.",
        ));
    }
    let runs = ledger["runs"]
        .as_array_mut()
        .ok_or_else(|| Failure::internal("Missing runs"))?;
    let index = match plan.waiting {
        Some(i) => i,
        None => {
            runs.push(json!({"id": id, "rule": rule, "trigger": {"kind": "manual", "at": at, "value": at}}));
            runs.len() - 1
        }
    };
    let run = &mut runs[index];
    run["via"] = json!("phone");
    run["approved"] = json!(plan.ask || run["approved"] == true);
    run["status"] = json!("running");
    run["startedAt"] = json!(at);
    Ok(run.clone())
}

/// Hold the ledger lock only to claim and finish. The action uses the tick's
/// project guardrail, receipt and normal session owners.
pub(crate) fn run(call: &Call, name: &str, revision: &str, yes: bool) -> Result<(), Failure> {
    crate::signin::may_work()?;
    crate::profile::config::opened(call)?;
    let file = path_of(call, "automationState");
    let file = Path::new(&file);
    let run = crate::shared::locked::with_file_lock(file, || {
        let rules = rules::rules(Path::new(&path_of(call, "automations")))?;
        let i = rules::position(&rules, name)
            .ok_or_else(|| Failure::new("not_found", format!("no automation {name}")))?;
        let mut ledger = scheduler::ledger(file)?;
        let run = start(&mut ledger, &rules[i], revision, yes)?;
        scheduler::saved(file, &ledger)?;
        Ok::<_, Failure>(run)
    })??;
    let outcome = crate::cli::output::quietly(|| action::automation(call, &run))
        .unwrap_or_else(|| Err(("failed", "Mesa could not run this rule.".into())));
    scheduler::update(file, |ledger| {
        if !ledger
            .get("worker")
            .is_some_and(|worker| worker["token"] == run["id"])
        {
            return None;
        }
        ledger.shift_remove("worker");
        tick::finish(ledger, &run["id"], outcome)
    })?
    .ok_or_else(|| Failure::internal("Automation run disappeared"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_run_requires_the_same_waiting_event_and_confirmation() {
        let rule = json!({"name":"Review", "enabled":true, "project":"harbor", "when":"pr",
            "pr":"opened", "run":"open", "goal":"Review it", "guardrail":"ask"});
        let mut ledger = json!({"installed":true,"observations":{},"runs":[]})
            .as_object()
            .unwrap()
            .clone();
        let empty = ledger.clone();
        assert_eq!(
            start(&mut ledger, &rule, "", true).unwrap_err().message,
            "This rule needs a pull request."
        );
        assert_eq!(ledger, empty);
        let id = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
        let trigger = json!({"kind":"pr","event":"opened","value":"opened:7","pr":7,
            "at":"2026-01-01T12:00:00Z","prUrl":"https://example.org/harbor/pull/7"});
        ledger["runs"] =
            json!([{"id":id,"rule":rule,"trigger":trigger,"status":"pending","approved":false}]);
        let ready = plan(&rule, ledger["runs"].as_array().unwrap()).unwrap();
        assert_eq!(ready.target.as_deref(), Some("pull request #7"));
        let revision = ready.revision;
        let pending = ledger.clone();
        assert!(start(&mut ledger, &rule, &revision, false).is_err());
        assert!(start(&mut ledger, &rule, "stale", true).is_err());
        assert_eq!(ledger, pending);
        let run = start(&mut ledger, &rule, &revision, true).unwrap();
        assert_eq!(run["trigger"], trigger);
        assert_eq!(run["approved"], true);
        assert_eq!(run["via"], "phone");
        assert_eq!(run["id"], id);
        tick::finish(&mut ledger, &run["id"], Ok(json!({}))).unwrap();
        ledger.shift_remove("worker");
        assert!(start(&mut ledger, &rule, &revision, true).is_err());
        assert_eq!(ledger["runs"].as_array().unwrap().len(), 1);
    }
}
