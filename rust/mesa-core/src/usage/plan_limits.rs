//! Plan limits (CONTEXT.md): how much of each agent's plan limits is used and when each resets,
//! as the agent last reported it. A Structured session's host keeps each reading it sees in the
//! profile's `usage-limits.json` (private), one per agent, so `mesa usage limits` answers with no
//! session open: Claude Code's `/usage` reply (usage/plan_usage.rs) and Codex's `rateLimits`.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::shared::state::{Change, iso};

/// The profile's readings, one per agent.
pub fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("usage-limits.json")
}

/// Each agent's newest reading; empty when there is none or the file does not read.
pub fn read(file: &Path) -> Map<String, Value> {
    match crate::shared::state::read_json(file) {
        Some(Some(Value::Object(all))) => all,
        _ => Map::new(),
    }
}

/// The model a Claude limit's label names in parentheses (`Current week (Lantern)`), none for
/// `all models`.
fn label_model(label: &str) -> Option<&str> {
    let (_, model) = label.rsplit_once(" (")?;
    model.strip_suffix(')').filter(|m| *m != "all models")
}

/// A window kind: `5h`, `daily`, `weekly`, or `weekly-model` for one model's week.
fn kind(weekly: bool, daily: bool, model: Option<&str>) -> &'static str {
    match (weekly, daily, model) {
        (true, _, Some(_)) => "weekly-model",
        (true, _, None) => "weekly",
        (false, true, _) => "daily",
        _ => "5h",
    }
}

/// One limit as a reading keeps it: `{label, kind, model?, percent, resets?}`, `resets` an ISO time.
fn limit(
    label: String,
    kind: &str,
    model: Option<&str>,
    percent: Value,
    resets: Option<i64>,
) -> Value {
    let mut l = json!({"label": label, "kind": kind});
    if let Some(model) = model {
        l["model"] = json!(model);
    }
    l["percent"] = percent;
    if let Some(at) = resets {
        l["resets"] = json!(iso(at));
    }
    l
}

/// A reading of Claude Code's `/usage` reply at `now_ms`; none for a reply with no limit.
pub fn claude_reading(text: &str, now_ms: i64) -> Option<Value> {
    let report = crate::usage::plan_usage::parse(text)?;
    let limits: Vec<Value> = report["limits"]
        .as_array()?
        .iter()
        .map(|l| {
            let label = l["label"].as_str().unwrap_or_default();
            let lower = label.to_lowercase();
            let model = label_model(label);
            let kind = kind(
                lower.contains("week"),
                lower.contains("day") || lower.contains("daily"),
                model,
            );
            let resets = l["resets"]
                .as_str()
                .and_then(|r| crate::usage::plan_usage::resets_at(r, now_ms));
            limit(label.to_owned(), kind, model, l["percent"].clone(), resets)
        })
        .collect();
    Some(json!({"limits": limits}))
}

/// One window of a Codex snapshot (`primary`, `secondary`), its kind by its length.
fn codex_window(w: &Value, slot_weekly: bool, model: Option<&str>) -> Option<Value> {
    let percent = w["usedPercent"].as_f64()?;
    let (weekly, daily) = match w["windowDurationMins"].as_f64() {
        Some(mins) => (mins > 1440.0, mins > 360.0),
        None => (slot_weekly, false),
    };
    // A free plan's window is 30 days.
    let monthly = w["windowDurationMins"]
        .as_f64()
        .is_some_and(|m| m > 20_160.0);
    let kind = match monthly {
        true => "monthly",
        false => kind(weekly, daily, model),
    };
    let name = match kind {
        "monthly" => "Monthly limit",
        "5h" => "5-hour limit",
        "daily" => "Daily limit",
        _ => "Weekly limit",
    };
    let label = model.map_or_else(|| name.to_owned(), |m| format!("{name} ({m})"));
    let resets = w["resetsAt"].as_f64().map(|s| (s * 1000.0) as i64);
    Some(limit(
        label,
        kind,
        model,
        crate::shared::js_json::number(percent),
        resets,
    ))
}

/// A reading of one Codex `rateLimits` snapshot (`account/rateLimits/updated`): its windows, its
/// plan and its credit balance when it names them. A snapshot of one model's limit (a `limitId`
/// other than `codex`) carries that model on each limit.
pub fn codex_reading(snapshot: &Value) -> Option<Value> {
    let id = snapshot["limitId"].as_str().filter(|i| !i.is_empty());
    let model = id.filter(|i| *i != "codex").map(|i| {
        snapshot["limitName"]
            .as_str()
            .or(snapshot["normalModelSlug"].as_str())
            .unwrap_or(i)
    });
    let limits: Vec<Value> = [("primary", false), ("secondary", true)]
        .into_iter()
        .filter_map(|(slot, weekly)| codex_window(&snapshot[slot], weekly, model))
        .collect();
    if limits.is_empty() {
        return None;
    }
    let mut reading = json!({"limits": limits});
    if let Some(plan) = snapshot["planType"].as_str().filter(|p| *p != "unknown") {
        reading["plan"] = json!(plan);
    }
    let credits = &snapshot["credits"];
    if credits["unlimited"] == true {
        reading["balance"] = json!("unlimited");
    } else if let Some(balance) = credits["balance"]
        .as_str()
        .filter(|_| credits["hasCredits"] == true)
    {
        reading["balance"] = json!(balance);
    }
    Some(reading)
}

/// The `rateLimits` snapshot a Codex app-server line carries: its update notification, or the
/// answer to a read of it.
pub(crate) fn rate_limits(e: &Value) -> Option<&Value> {
    let read = e["id"]
        .as_str()
        .is_some_and(|id| id.starts_with("account/rateLimits/read#"));
    let snapshot = if e["method"] == "account/rateLimits/updated" {
        &e["params"]["rateLimits"]
    } else if read {
        &e["result"]["rateLimits"]
    } else {
        return None;
    };
    snapshot.is_object().then_some(snapshot)
}

/// `reading` kept as `agent`'s newest, from `source` in `session` (if any). A Codex reading
/// replaces only the limits of its own scope (the plan's, or one model's), so each scope's
/// snapshot adds to the others'.
pub fn record(
    file: &Path,
    agent: &str,
    reading: Value,
    source: &str,
    session: Option<&str>,
) -> Option<()> {
    crate::shared::state::change_json::<(), ()>(file, |current| {
        let mut all = current
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        // A failed read keeps the last numbers (they go stale), noting when it was tried.
        if reading.get("status").is_some()
            && let Some(old) = all.get_mut(agent).filter(|old| old.get("limits").is_some())
        {
            old["triedAt"] = json!(crate::shared::state::now_iso());
            old["triedStatus"] = reading["status"].clone();
            return Change::Next(Value::Object(all), ());
        }
        let mut next = json!({"at": crate::shared::state::now_iso(), "source": source});
        if let Some(session) = session {
            next["session"] = json!(session);
        }
        let mut limits = reading["limits"].as_array().cloned().unwrap_or_default();
        if agent == "codex"
            && let Some(old) = all.get("codex")
        {
            let scope = limits.first().map(|l| l["model"].clone());
            let kept = old["limits"].as_array().into_iter().flatten();
            let mut others: Vec<Value> = kept
                .filter(|l| Some(&l["model"]) != scope.as_ref())
                .cloned()
                .collect();
            others.append(&mut limits);
            limits = others;
            for key in ["plan", "balance"] {
                if let Some(v) = old.get(key).filter(|_| reading.get(key).is_none()) {
                    next[key] = v.clone();
                }
            }
        }
        for key in ["plan", "balance", "status", "reason"] {
            if let Some(v) = reading.get(key) {
                next[key] = v.clone();
            }
        }
        if reading.get("status").is_none() {
            next["limits"] = json!(limits);
        }
        all.insert(agent.to_owned(), next);
        Change::Next(Value::Object(all), ())
    })?
    .ok()
}

/// What a Structured session's host does with each event its agent prints: a `/usage` reply
/// (Claude Code) or a `rateLimits` snapshot (Codex) kept as the agent's newest reading.
pub fn observe(file: &Path, agent: &str, event: &Value, session: &str) {
    let reading = match agent {
        "claude" => crate::sessions::host::controls::synthetic_text(event)
            .and_then(|text| claude_reading(&text, crate::shared::state::now_ms()))
            .map(|r| (r, "/usage")),
        "codex" => rate_limits(event)
            .and_then(codex_reading)
            .map(|r| (r, "rateLimits")),
        _ => None,
    };
    if let Some((reading, source)) = reading {
        let _ = record(file, agent, reading, source, Some(session));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        std::env::temp_dir()
            .join(format!(
                "mesa-limits-{}",
                crate::shared::state::uuid().unwrap_or_default()
            ))
            .join("usage-limits.json")
    }

    #[test]
    fn a_claude_reply_reads_as_limits_with_kinds() {
        let now = crate::shared::schema::iso_ms("2026-11-16T16:00:00.000Z").unwrap();
        let text = "Current session: 14% used \u{b7} resets 2:10pm (Etc/GMT+8)\nCurrent week (all models): 3% used\nCurrent week (Lantern): 1% used";
        let r = claude_reading(text, now).unwrap();
        assert_eq!(
            r["limits"],
            json!([
                {"label": "Current session", "kind": "5h", "percent": 14, "resets": "2026-11-16T22:10:00.000Z"},
                {"label": "Current week (all models)", "kind": "weekly", "percent": 3},
                {"label": "Current week (Lantern)", "kind": "weekly-model", "model": "Lantern", "percent": 1}
            ])
        );
        assert!(claude_reading("no limits here", now).is_none());
    }

    #[test]
    fn codex_snapshots_add_up_by_scope() {
        let file = temp();
        let plan = json!({"method": "account/rateLimits/updated", "params": {"rateLimits": {
            "limitId": "codex", "planType": "plus", "credits": {"hasCredits": true, "unlimited": false, "balance": "12.5"},
            "primary": {"usedPercent": 42, "windowDurationMins": 300, "resetsAt": 1_800_000_000},
            "secondary": {"usedPercent": 7, "windowDurationMins": 10080}}}});
        let model = json!({"method": "account/rateLimits/updated", "params": {"rateLimits": {
            "limitId": "codex_tide", "limitName": "Tide", "secondary": {"usedPercent": 90, "windowDurationMins": 10080}}}});
        observe(&file, "codex", &plan, "ab12cd34");
        observe(&file, "codex", &model, "ab12cd34");
        observe(
            &file,
            "codex",
            &json!({"method": "account/rateLimits/updated", "params": {"rateLimits": {}}}),
            "ab12cd34",
        );
        let month = json!({"primary": {"usedPercent": 64, "windowDurationMins": 43200}});
        assert_eq!(
            codex_reading(&month).unwrap()["limits"],
            json!([{"label": "Monthly limit", "kind": "monthly", "percent": 64}])
        );
        let codex = &read(&file)["codex"];
        assert_eq!(codex["source"], "rateLimits");
        assert_eq!(codex["session"], "ab12cd34");
        assert_eq!(codex["plan"], "plus");
        assert_eq!(codex["balance"], "12.5");
        assert_eq!(
            codex["limits"],
            json!([
                {"label": "5-hour limit", "kind": "5h", "percent": 42, "resets": "2027-01-15T08:00:00.000Z"},
                {"label": "Weekly limit", "kind": "weekly", "percent": 7},
                {"label": "Weekly limit (Tide)", "kind": "weekly-model", "model": "Tide", "percent": 90}
            ])
        );
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn a_claude_usage_reply_in_the_stream_is_kept() {
        let file = temp();
        let event = json!({"type": "assistant", "message": {"model": "<synthetic>", "content": [{"type": "text", "text": "Current session: 5% used"}]}});
        observe(&file, "claude", &event, "ab12cd34");
        observe(
            &file,
            "claude",
            &json!({"type": "assistant", "message": {"model": "<synthetic>", "content": "Set effort level to high"}}),
            "ab12cd34",
        );
        assert_eq!(read(&file)["claude"]["limits"][0]["percent"], 5);
        assert_eq!(read(&file)["claude"]["source"], "/usage");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
