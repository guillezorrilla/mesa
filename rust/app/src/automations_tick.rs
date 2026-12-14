//! `mesa automations tick` with the scheduler installed and a rule enabled
//! (automations/service.ts `tick`, triggers.ts `observeRules`) when nothing is due: the cron and
//! file rules observed into the run ledger, the worker claimed and let go, and the notices
//! delivered. A tick that queues a run, a ledger with runs and a state rule are the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::dispatch::Call;

/// triggers.ts `due`: whether a minute in (after, until] matches `expression`, in local time;
/// `None` when unsure.
fn due(expression: &str, after: i64, until: i64) -> Option<bool> {
    let fields = crate::automation_rules::cron_fields(expression)?;
    let words: Vec<&str> = crate::schema::js_trim(expression)
        .split(crate::schema::is_js_space)
        .filter(|w| !w.is_empty())
        .collect();
    let any_day = words[2] == "*" || words[4] == "*";
    let mut at = after.div_euclid(60_000) * 60_000 + 60_000;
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
            return Some(true);
        }
        at += 60_000;
    }
    Some(false)
}

/// `observeRules` over `ledger` for cron and file rules: whether one triggers; `None` when unsure.
fn observe(
    call: &Call,
    ledger: &mut Map<String, Value>,
    rules: &[&Value],
    now: i64,
) -> Option<bool> {
    let at = crate::state::iso(now);
    let observed_at = ledger
        .get("observedAt")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let mut triggered = false;
    for rule in rules {
        let key = hex(Sha256::digest(crate::js_json::compact(rule).as_bytes()).as_slice());
        match rule["when"].as_str()? {
            "cron" => {
                let after = match &observed_at {
                    Some(at) => crate::schema::iso_ms(at)?,
                    None => now - 60_000,
                };
                triggered |= due(rule["cron"].as_str()?, after, now)?;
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
                let previous = observations.insert(key, json!(value));
                triggered |= previous.is_some_and(|p| p != json!(value));
            }
            _ => return None,
        }
    }
    if observed_at.is_none_or(|o| at > o) {
        ledger.insert("observedAt".into(), json!(at));
    }
    Some(triggered)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The tick for the profile's enabled `rules` with its scheduler installed; `None` when a run would
/// be queued, or when unsure, before anything is written.
pub fn answer(call: &Call, rules: &[Value]) -> Option<ExitCode> {
    let enabled: Vec<&Value> = rules.iter().filter(|r| r["enabled"] == true).collect();
    let file = crate::profile::path(call, "automationState")?;
    let file = Path::new(&file);
    // Settled before the ledger is touched: whether the tick claims the worker with nothing due,
    // then the notices as `notifications deliver` sends them (a busy tick sends none).
    let now = crate::state::now_ms();
    let mut before = crate::scheduler::ledger(file)?;
    if before["installed"] != true || observe(call, &mut before, &enabled, now)? {
        return None;
    }
    let busy = |ledger: &Map<String, Value>| {
        ledger
            .get("worker")
            .and_then(|w| w["pid"].as_f64())
            .is_some_and(crate::process::alive)
    };
    let notification = if busy(&before) {
        Value::Null
    } else {
        crate::inbox::deliver(call)?
    };
    let token = crate::receipt_write::ulid(crate::state::now_ms())?;
    let pid = std::process::id();
    let claimed = crate::state::locked(file, || -> Option<bool> {
        let mut ledger = crate::scheduler::ledger(file)?;
        if ledger["installed"] != true {
            return None;
        }
        if observe(call, &mut ledger, &enabled, now)? {
            return None;
        }
        let busy = busy(&ledger);
        if !busy {
            ledger.insert("worker".into(), json!({"token": token, "pid": pid}));
        }
        crate::scheduler::save(file, &ledger)?;
        Some(!busy)
    })??;
    // A worker that came up meanwhile: busy, with the notices already sent.
    let data = if claimed {
        // Nothing queued: the loop finds no run, and the worker is let go.
        crate::scheduler::update(file, |ledger| {
            if ledger.get("worker").is_some_and(|w| w["token"] == token) {
                ledger.remove("worker");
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
        assert_eq!(due("* * * * *", 0, 60_000), Some(true));
        assert_eq!(due("* * * * *", 0, 59_999), Some(false));
    }
}
