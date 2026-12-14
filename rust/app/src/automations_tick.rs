//! `mesa automations tick` with the scheduler installed and a rule enabled
//! (automations/service.ts `tick`, triggers.ts `observeRules`): the cron and file rules observed
//! into the run ledger, runs queued (pending when their guardrail asks), the worker claimed,
//! waiting runs whose rule is gone cancelled, the worker let go, and the notices delivered. A tick
//! that would run an action, interrupt a running run, or watch a state rule is the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::dispatch::Call;

/// triggers.ts `due`: the latest minute in (after, until] that matches `expression`, in local
/// time; `None` when unsure.
fn due(expression: &str, after: i64, until: i64) -> Option<Option<i64>> {
    let fields = crate::automation_rules::cron_fields(expression)?;
    let words: Vec<&str> = crate::schema::js_trim(expression)
        .split(crate::schema::is_js_space)
        .filter(|w| !w.is_empty())
        .collect();
    let any_day = words[2] == "*" || words[4] == "*";
    let mut at = after.div_euclid(60_000) * 60_000 + 60_000;
    let mut latest = None;
    while at <= until {
        let local = crate::local_time::at(at)?;
        let weekday = (at + crate::local_time::offset_ms(at)?)
            .div_euclid(86_400_000)
            .wrapping_add(4)
            .rem_euclid(7);
        let has = |n: usize, v: i64| fields[n][v as usize];
        let (day, wday) = (has(2, local.day), has(4, weekday));
        let days = if any_day { day && wday } else { day || wday };
        if has(0, local.minute) && has(1, local.hour) && has(3, local.month) && days {
            latest = Some(at);
        }
        at += 60_000;
    }
    Some(latest)
}

/// `observeRules` over `ledger` for cron and file rules: each rule that triggers, with its
/// trigger; `None` when unsure.
fn observe(
    call: &Call,
    ledger: &mut Map<String, Value>,
    rules: &[&Value],
    now: i64,
) -> Option<Vec<(Value, Value)>> {
    let at = crate::state::iso(now);
    let observed_at = ledger
        .get("observedAt")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let mut observed = Vec::new();
    for rule in rules {
        let key = hex(Sha256::digest(crate::js_json::compact(rule).as_bytes()).as_slice());
        match rule["when"].as_str()? {
            "cron" => {
                let after = match &observed_at {
                    Some(at) => crate::schema::iso_ms(at)?,
                    None => now - 60_000,
                };
                if let Some(occurrence) = due(rule["cron"].as_str()?, after, now)? {
                    let value = crate::state::iso(occurrence);
                    observed.push((
                        (*rule).clone(),
                        json!({"kind": "cron", "at": at, "value": value}),
                    ));
                }
            }
            "file" => {
                // findProject: an unregistered project throws, which the original words.
                let project = registry.iter().find(|e| e["name"] == rule["project"])?;
                let value = match crate::files::checked_file(
                    project["path"].as_str()?,
                    rule["file"].as_str()?,
                )? {
                    Ok(path) => hex(Sha256::digest(std::fs::read(path).ok()?).as_slice()),
                    Err(("not_found", _)) => "missing".to_owned(),
                    Err(_) => return None,
                };
                let observations = ledger.get_mut("observations")?.as_object_mut()?;
                if let Some(previous) = observations.insert(key, json!(value))
                    && previous != json!(value)
                {
                    let trigger =
                        json!({"kind": "file", "at": at, "previous": previous, "value": value});
                    observed.push(((*rule).clone(), trigger));
                }
            }
            _ => return None,
        }
    }
    if observed_at.is_none_or(|o| at > o) {
        ledger.insert("observedAt".into(), json!(at));
    }
    Some(observed)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn busy(ledger: &Map<String, Value>) -> bool {
    ledger
        .get("worker")
        .and_then(|w| w["pid"].as_f64())
        .is_some_and(crate::process::alive)
}

/// The tick's claim: the observed runs queued, then the worker claimed unless a live one holds it.
/// The runs the claim interrupts (those running), or `Some(None)` when busy; `None` when unsure.
fn claim(
    call: &Call,
    ledger: &mut Map<String, Value>,
    enabled: &[&Value],
    now: i64,
    token: &str,
) -> Option<Option<Vec<Value>>> {
    for (rule, trigger) in observe(call, ledger, enabled, now)? {
        let status = if rule["guardrail"] == "ask" {
            "pending"
        } else {
            "queued"
        };
        let id = crate::receipt_write::ulid(crate::state::now_ms())?;
        let run = json!({"id": id, "rule": rule, "trigger": trigger, "status": status, "approved": false});
        ledger.get_mut("runs")?.as_array_mut()?.push(run);
    }
    if busy(ledger) {
        return Some(None);
    }
    let interrupted = ledger["runs"]
        .as_array()?
        .iter()
        .filter(|r| r["status"] == "running")
        .map(|r| r["id"].clone())
        .collect();
    ledger.insert(
        "worker".into(),
        json!({"token": token, "pid": std::process::id()}),
    );
    Some(Some(interrupted))
}

/// The loop's first pass: waiting runs whose rule is no longer enabled as written, cancelled;
/// whether a queued run is left, which the original would run.
fn settle(ledger: &mut Map<String, Value>, rules: &[Value]) -> Option<bool> {
    let at = crate::state::iso(crate::state::now_ms());
    let current: Vec<String> = rules
        .iter()
        .filter(|r| r["enabled"] == true)
        .map(crate::js_json::compact)
        .collect();
    let mut queued = false;
    for run in ledger.get_mut("runs")?.as_array_mut()?.iter_mut() {
        if run["status"] != "queued" && run["status"] != "pending" {
            continue;
        }
        if current.contains(&crate::js_json::compact(&run["rule"])) {
            queued |= run["status"] == "queued";
            continue;
        }
        let run = run.as_object_mut()?;
        run.insert("status".into(), json!("cancelled"));
        run.insert("endedAt".into(), json!(at));
        run.insert("reason".into(), json!("rule removed, disabled or changed"));
    }
    Some(queued)
}

/// Whether the claimed tick is the original's: a run it interrupts, whose session the original
/// stops and whose failure the notices then carry, or a queued run to act on.
fn the_originals(
    ledger: &Map<String, Value>,
    rules: &[Value],
    interrupted: &[Value],
) -> Option<bool> {
    if !interrupted.is_empty() {
        return Some(true);
    }
    settle(&mut ledger.clone(), rules)
}

/// The tick for the profile's `rules` with its scheduler installed; `None` when the original
/// would act, or when unsure, before anything is written.
pub fn answer(call: &Call, rules: &[Value]) -> Option<ExitCode> {
    let enabled: Vec<&Value> = rules.iter().filter(|r| r["enabled"] == true).collect();
    let file = crate::profile::path(call, "automationState")?;
    let file = Path::new(&file);
    let now = crate::state::now_ms();
    let token = crate::receipt_write::ulid(now)?;
    // Settled on the ledger as read before anything is written: the claim and what follows it,
    // then the notices as `notifications deliver` sends them (a busy tick sends none).
    let mut before = crate::scheduler::run_ledger(file)?;
    if before["installed"] != true {
        return None;
    }
    let trial = claim(call, &mut before, &enabled, now, &token)?;
    if let Some(interrupted) = &trial
        && the_originals(&before, rules, interrupted)?
    {
        return None;
    }
    let notification = match trial {
        None => Value::Null,
        Some(_) => crate::inbox::deliver(call)?,
    };
    let claimed = crate::state::locked(file, || -> Option<Option<Vec<Value>>> {
        let mut ledger = crate::scheduler::run_ledger(file)?;
        if ledger["installed"] != true {
            return None;
        }
        let claimed = claim(call, &mut ledger, &enabled, now, &token)?;
        if let Some(interrupted) = &claimed
            && the_originals(&ledger, rules, interrupted)?
        {
            return None;
        }
        crate::scheduler::save(file, &ledger)?;
        Some(claimed)
    })??;
    // A worker that came up meanwhile: busy, with the notices already sent.
    let data = if claimed.is_some() {
        // shortcut: a run another tick queues between the claim and here stays queued for the
        // next tick, where the original would run it now; rare, as both ticks race the minute.
        crate::scheduler::update_runs(file, |l| settle(l, rules))??;
        crate::scheduler::update_runs(file, |ledger| {
            if ledger.get("worker").is_some_and(|w| w["token"] == token) {
                ledger.shift_remove("worker");
            }
        })?;
        json!({"inert": false, "runs": [], "notification": notification})
    } else {
        json!({"busy": true, "runs": []})
    };
    let text = crate::yaml_out::document(&data, None)?;
    Some(crate::output::say_data(call.json, &data, text.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minute_past_is_due_for_every_minute() {
        assert_eq!(due("* * * * *", 0, 120_000), Some(Some(120_000)));
        assert_eq!(due("* * * * *", 0, 59_999), Some(None));
    }
}
