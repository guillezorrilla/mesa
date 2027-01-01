//! Run one rule now, without observing other rules or advancing the scheduler's clock.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::{action, rules, scheduler, tick};
use crate::bots::advisor::advises;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::context::path_of;
use crate::shared::state;

struct Plan {
    revision: String,
    ask: bool,
    target: Option<String>,
    waiting: Option<usize>,
}

fn matches(rule: &Value, trigger: &Value) -> bool {
    let text = |k: &str| trigger[k].as_str().filter(|v| !v.is_empty());
    if trigger["refused"] == true || text("value").is_none() {
        return false;
    }
    let event = rule["enabled"] == true && trigger["kind"] == rule["when"];
    match rule["when"].as_str() {
        Some("pr") => {
            event
                && trigger["event"] == rule["pr"]
                && (trigger["pr"].is_number() || text("tag").is_some())
        }
        Some("ticket") if rule.get("changes").is_some() => event && text("excerpt").is_some(),
        Some("ticket") => {
            event
                && text("view").is_some_and(|view| {
                    rule["savedView"]
                        .as_str()
                        .or_else(|| rule["view"].as_str())
                        .is_none_or(|v| crate::tickets::views::same(v, view))
                })
        }
        _ => trigger["kind"] == "manual",
    }
}

/// Only a waiting event for this exact definition can be dispatched. Never replay
/// completed work, or let a phone supply a trigger or the text to run.
fn plan(rule: &Value, runs: &[Value]) -> Result<Plan, &'static str> {
    // Bot requests come from bot settings, never from an editable schedule.
    if rule["when"] == "asked" {
        return Err("Manage bot requests in Bots.");
    }
    let waiting = runs.iter().rposition(|run| {
        matches!(run["status"].as_str(), Some("pending" | "queued"))
            && (run["rule"] == *rule || advises::matches_review(rule, &run["rule"]))
            && matches(rule, &run["trigger"])
    });
    if waiting.is_none() {
        match rule["when"].as_str().unwrap_or_default() {
            "pr" if rule["pr"] == "released" => return Err("This rule needs a new release."),
            "pr" => return Err("This rule needs a pull request."),
            "ticket" => return Err("This rule needs a ticket."),
            _ => {}
        }
    }
    let run = waiting.map(|i| &runs[i]);
    let target = run.and_then(|r| {
        let trigger = &r["trigger"];
        if let Some(pr) = trigger.get("pr") {
            return Some(format!("pull request #{pr}"));
        }
        if let Some(tag) = trigger["tag"].as_str() {
            return Some(format!("release {tag}"));
        }
        if trigger["kind"] == "ticket" {
            return trigger["value"].as_str().map(|id| format!("ticket {id}"));
        }
        None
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
    via: &str,
) -> Result<(Value, Vec<Value>), Failure> {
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
    let busy = || Failure::new("locked", "The scheduler is busy. Try again shortly.");
    if ledger.get("stopping") == Some(&json!(true)) || scheduler::operating(ledger) {
        return Err(busy());
    }
    let interrupted = tick::take_worker(ledger, &id).flatten().ok_or_else(busy)?;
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
    run["via"] = json!(via);
    run["approved"] = json!(plan.ask || run["approved"] == true);
    run["status"] = json!("running");
    run["startedAt"] = json!(at);
    Ok((run.clone(), interrupted))
}

pub(crate) fn preview(rule: &Value, runs: &[Value]) -> Value {
    match plan(rule, runs) {
        Ok(plan) => json!({"revision": plan.revision, "ask": plan.ask, "target": plan.target}),
        Err(reason) => json!({"reason": reason}),
    }
}

fn rule(call: &Call) -> Result<Value, Failure> {
    let mut rules = rules::rules(Path::new(&path_of(call, "automations")))?;
    let name = call.arg("name");
    let i = rules::position(&rules, name)
        .ok_or_else(|| Failure::new("not_found", format!("no automation {name}")))?;
    Ok(rules.swap_remove(i))
}

fn planned(call: &Call) -> Result<Value, Failure> {
    crate::profile::config::opened(call)?;
    let rule = rule(call)?;
    let ledger = scheduler::ledger(Path::new(&path_of(call, "automationState")))?;
    let runs = ledger["runs"]
        .as_array()
        .ok_or_else(|| Failure::internal("Missing runs"))?;
    let mut result = preview(&rule, runs);
    result["rule"] = rule;
    Ok(result)
}

pub fn answer(call: &Call) -> ExitCode {
    if call.name == "automations plan" {
        return match planned(call) {
            Ok(plan) => {
                let text = match plan["reason"].as_str() {
                    Some(reason) => reason.to_owned(),
                    None => {
                        let target = plan["target"]
                            .as_str()
                            .map(|s| format!(" for {s}"))
                            .unwrap_or_default();
                        let confirm = if plan["ask"] == true {
                            " with --yes to confirm"
                        } else {
                            ""
                        };
                        format!(
                            "Ready{target}{confirm}. Revision: {}",
                            plan["revision"].as_str().unwrap_or_default()
                        )
                    }
                };
                say_data(call.json, &plan, &text)
            }
            Err(failure) => failure.answer(call.json),
        };
    }
    super::dispatch::run(call)
}

/// Only the action's process ever owns the saved PID, including on a failed final write.
pub(super) fn work(call: &Call, via: &str, claimed: impl FnOnce(&Value)) -> Result<(), Failure> {
    crate::signin::may_work()?;
    crate::profile::config::opened(call)?;
    let file = path_of(call, "automationState");
    let file = Path::new(&file);
    let (run, interrupted) = crate::shared::locked::with_file_lock(file, || {
        let mut ledger = scheduler::ledger(file)?;
        let saved = rule(call)?;
        let claim = start(
            &mut ledger,
            &saved,
            call.flag("revision"),
            call.values.given("yes"),
            via,
        )?;
        if advises::review_rule(&saved) {
            let mut active = vec![saved];
            advises::reviews(call, &mut active, &crate::bots::store::list(call)?)?;
            if !active.contains(&claim.0["rule"]) {
                return Err(Failure::usage(
                    "Check this project's Advisor assignment before running the review.",
                ));
            }
        }
        scheduler::saved(file, &ledger)?;
        Ok::<_, Failure>(claim)
    })??;
    claimed(&run["id"]);
    let outcome = tick::to_stop(call, &interrupted)
        .ok_or_else(|| Failure::internal("Could not inspect interrupted automation sessions."))
        .and_then(|stops| tick::recover(call, file, &interrupted, &stops));
    let outcome = match outcome {
        Ok(()) => crate::cli::output::quietly(|| action::automation(call, &run))
            .unwrap_or_else(|| Err(("failed", "Mesa could not run this rule.".into()))),
        Err(failure) => Err(("failed", failure.message)),
    };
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
            start(&mut ledger, &rule, "", true, "phone")
                .unwrap_err()
                .message,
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
        assert!(start(&mut ledger, &rule, &revision, false, "phone").is_err());
        assert!(start(&mut ledger, &rule, "stale", true, "phone").is_err());
        assert_eq!(ledger, pending);
        let (run, _) = start(&mut ledger, &rule, &revision, true, "phone").unwrap();
        assert_eq!(run["trigger"], trigger);
        assert_eq!(run["approved"], true);
        assert_eq!(run["via"], "phone");
        assert_eq!(run["id"], id);
        tick::finish(&mut ledger, &run["id"], Ok(json!({}))).unwrap();
        ledger.shift_remove("worker");
        assert!(start(&mut ledger, &rule, &revision, true, "phone").is_err());
        assert_eq!(ledger["runs"].as_array().unwrap().len(), 1);
    }
}
