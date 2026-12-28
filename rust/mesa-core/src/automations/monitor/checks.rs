//! Read once before the ledger lock. Compare and queue together under the lock.
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

use super::{provider, sources};
use crate::shared::hash::sha256;

pub(crate) struct Batch {
    key: String,
    readings: HashMap<String, provider::Reading>,
}

pub(crate) fn key(bot: &Value, rule: &Value) -> String {
    sha256(
        json!([bot["id"], rule["project"], rule["name"]])
            .to_string()
            .as_bytes(),
    )
}

fn account(key: &str, row: &Value) -> String {
    sha256(
        json!([key, row["source"], row["scope"]])
            .to_string()
            .as_bytes(),
    )
}

pub(crate) fn method(rule: &Value) -> &'static str {
    let rows = sources(&rule["monitor"]);
    if rule["when"] != "cron" || !rows.iter().any(|s| s["check"] == "status") {
        "agent"
    } else if rows.iter().all(|s| s["check"] == "status") {
        "status"
    } else {
        "mixed"
    }
}

pub(crate) fn read(profile: &str, bot: &Value, rule: &Value, now: i64) -> Batch {
    let key = key(bot, rule);
    let mut readings = HashMap::new();
    for row in sources(&rule["monitor"]) {
        if row["check"] == "status" {
            let id = account(&key, row);
            readings
                .entry(id.clone())
                .or_insert_with(|| provider::read(profile, &id, row, now));
        }
    }
    Batch { key, readings }
}

fn observation(seen: &Map<String, Value>, key: &str) -> Option<Value> {
    match seen.get(key) {
        Some(value) => serde_json::from_str(value.as_str()?)
            .ok()
            .filter(Value::is_object),
        None => Some(json!({})),
    }
}

fn increment(data: &mut Value, field: &str) {
    data[field] = json!(data[field].as_u64().unwrap_or_default() + 1);
}

/// None is an invalid observation. False means no new delivery is needed.
pub(crate) fn observe(
    ledger: &mut Map<String, Value>,
    rule: &Value,
    batch: &Batch,
    trigger: &mut Value,
    waits: bool,
) -> Option<bool> {
    let seen = ledger.get_mut("observations")?.as_object_mut()?;
    let mut totals = observation(seen, &batch.key)?;
    let mut changes = Vec::new();
    let agent = method(rule) == "mixed";
    let mut checked = HashSet::new();
    let mut unavailable = false;
    let mut outages = Vec::new();
    for (i, row) in sources(&rule["monitor"]).iter().enumerate() {
        if row["check"] != "status" {
            continue;
        }
        let id = account(&batch.key, row);
        if !checked.insert(id.clone()) {
            continue;
        }
        let mut state = observation(seen, &id)?;
        increment(&mut totals, "sourceChecks");
        let reason = match batch.readings.get(&id)? {
            Err(problem) => {
                unavailable = true;
                if state["result"] != "unavailable" {
                    outages.push(format!("source #{}: {problem}", i + 1));
                }
                increment(&mut totals, "unavailableChecks");
                state["result"] = json!("unavailable");
                *problem
            }
            Ok(status) => {
                let changed = if status.problem {
                    state["identity"] != status.identity || state["problem"] != true
                } else {
                    state["problem"] == true
                };
                state["identity"] = json!(status.identity);
                state["problem"] = json!(status.problem);
                state["result"] = json!(status.summary);
                if changed {
                    let why = if status.problem {
                        "action needed"
                    } else {
                        "recovered"
                    };
                    changes.push(format!("#{} {why}: {}", i + 1, status.summary));
                    why
                } else if status.problem {
                    "unchanged failure"
                } else {
                    "healthy"
                }
            }
        };
        state["reason"] = json!(reason);
        state["at"] = trigger["at"].clone();
        seen.insert(id, json!(state.to_string()));
    }
    let deliver = !changes.is_empty() || (agent && !waits);
    let restored = totals["outage"] == true && !unavailable;
    let runs = ledger.get_mut("runs")?.as_array_mut()?;
    // One failed check per outage feeds the existing Inbox. No dispatch or raw error text.
    if !outages.is_empty() || (restored && !deliver) {
        let id = crate::receipts::write::ulid(crate::shared::state::now_ms())?;
        let (status, reason) = if restored {
            (
                "skipped",
                "Status available again, no new change".to_owned(),
            )
        } else {
            (
                "failed",
                format!("Monitor unavailable: {}", outages.join(", ")),
            )
        };
        runs.push(json!({
            "id":id,"rule":rule,"trigger":trigger,"status":status,"approved":false,
            "endedAt":trigger["at"],"reason":reason
        }));
    }
    let combined = if changes.is_empty() {
        false
    } else {
        let summary = format!("{} {}", trigger["at"].as_str()?, changes.join(", "));
        let combined = combine(runs, rule, &summary);
        if !combined {
            trigger["excerpt"] = json!(summary);
        }
        combined
    };
    let dispatch = deliver && !combined;
    let reason = if combined {
        "combined with waiting delivery"
    } else if !changes.is_empty() {
        "status changed"
    } else if agent && waits {
        "agent check already waiting"
    } else if agent {
        "requires agent"
    } else if unavailable {
        "source unavailable"
    } else {
        "no actionable change"
    };
    if !dispatch {
        increment(&mut totals, "skippedCalls");
    }
    totals["outage"] = json!(unavailable);
    totals["lastCheck"] = trigger["at"].clone();
    totals["reason"] = json!(reason);
    ledger
        .get_mut("observations")?
        .as_object_mut()?
        .insert(batch.key.clone(), json!(totals.to_string()));
    Some(dispatch)
}

// A pending or approved request must keep exactly the evidence shown to the person.
fn combine(runs: &mut [Value], rule: &Value, summary: &str) -> bool {
    let Some(run) = runs.iter_mut().rev().find(|r| {
        r["rule"] == *rule
            && r["trigger"]["kind"] == "cron"
            && r["approved"] != true
            && r["status"] == "queued"
    }) else {
        return false;
    };
    let prior = run["trigger"]["excerpt"].as_str().unwrap_or_default();
    let mut combined = run["trigger"].clone();
    combined["excerpt"] = json!(if prior.is_empty() {
        summary.to_owned()
    } else {
        format!("{prior}; {summary}")
    });
    if !super::fits(rule, &combined) {
        return false;
    }
    run["trigger"] = combined;
    true
}

pub(crate) fn matches(run: &Value, rule: &Value, key: &str) -> bool {
    if let Some(saved) = run["result"]["monitorKey"].as_str() {
        return saved == key;
    }
    let of = &run["rule"];
    of.get("monitor").is_some()
        && ["name", "bot", "project"]
            .iter()
            .all(|k| of[*k] == rule[*k])
}

/// Read models only. No credential lookup or network access while listing or previewing.
pub(crate) fn describe(rule: &mut Value, bot: &Value, ledger: &Map<String, Value>) {
    if rule["when"] != "cron" || rule.get("monitor").is_none() {
        return;
    }
    let key = key(bot, rule);
    let seen = ledger.get("observations").and_then(Value::as_object);
    let saved = |key: &str| seen.and_then(|s| observation(s, key)).unwrap_or_default();
    let mut totals = saved(&key);
    if !totals.is_object() {
        totals = json!({});
    }
    for field in ["sourceChecks", "skippedCalls", "unavailableChecks"] {
        if totals[field].is_null() {
            totals[field] = json!(0);
        }
    }
    let method = method(rule);
    let mut details = Vec::new();
    for row in sources(&rule["monitor"]) {
        let mut source = json!({"source":row["source"],"scope":row["scope"]});
        if row["check"] == "status" {
            let id = account(&key, row);
            let status = saved(&id);
            source["method"] = json!("status");
            if !bot["id"].is_null() {
                source["account"] = json!(id);
            }
            for field in ["at", "result", "reason"] {
                source[field] = status[field].clone();
            }
        } else {
            source["method"] = json!("agent");
        }
        details.push(source);
    }
    let fields = rule["cron"]
        .as_str()
        .and_then(crate::automations::cron::fields);
    totals["maxTurnsPerDay"] = json!(fields.map(|f| {
        f[..2]
            .iter()
            .map(|field| field.iter().filter(|v| **v).count())
            .product::<usize>()
    }));
    totals["method"] = json!(method);
    totals["sources"] = json!(details);
    let runs = ledger
        .get("runs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|r| matches(r, rule, &key));
    if method == "agent"
        && let Some(last) = runs.clone().rfind(|r| r["trigger"]["kind"] == "cron")
    {
        totals["lastCheck"] = last["trigger"]["at"].clone();
        totals["reason"] = json!("requires agent");
    }
    totals["dispatchedTurns"] = json!(
        runs.clone()
            .filter(|r| r["status"] == "done" && r["trigger"]["kind"] == "cron")
            .count()
    );
    totals["manualTurns"] = json!(
        runs.filter(|r| r["status"] == "done" && r["trigger"]["kind"] == "manual")
            .count()
    );
    rule["monitorStats"] = totals;
}
