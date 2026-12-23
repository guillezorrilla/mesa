//! Codex's `rateLimits` snapshots read as Plan limits (CONTEXT.md), wherever one comes from: a
//! Structured session's stream (usage/limits/plan_limits.rs) or an account read (usage/polling/codex_account.rs).

use serde_json::{Map, Value, json};

use crate::usage::limits::reading::{kind_for, kind_words, limit};

/// One window of a snapshot (`primary`, `secondary`), its kind by its length, else `unsized_kind`.
fn window(w: &Value, unsized_kind: &str, model: Option<&str>) -> Option<Value> {
    let percent = w["usedPercent"].as_f64()?;
    let kind = match w["windowDurationMins"].as_f64() {
        // A free plan's window is 30 days.
        Some(mins) if mins > 20_160.0 => "monthly",
        Some(mins) if mins > 1440.0 => "weekly",
        Some(mins) if mins > 360.0 => "daily",
        Some(_) => "5h",
        None => unsized_kind,
    };
    let name = format!("{} limit", kind_words(kind));
    let label = model.map_or_else(|| name.clone(), |m| format!("{name} ({m})"));
    let resets = w["resetsAt"].as_f64().map(|s| (s * 1000.0) as i64);
    Some(limit(&label, kind_for(kind, model), model, percent, resets))
}

/// The model a snapshot's limit is of, as Codex names it: none for the plan's own (`codex`).
pub fn model_of(snapshot: &Value) -> Option<&str> {
    let id = snapshot["limitId"].as_str().filter(|i| !i.is_empty())?;
    (id != "codex").then(|| {
        snapshot["limitName"]
            .as_str()
            .or(snapshot["normalModelSlug"].as_str())
            .unwrap_or(id)
    })
}

/// A reading of one Codex `rateLimits` snapshot (`account/rateLimits/updated`): its windows, its
/// plan and its credit balance when it names them. A snapshot of one model's limit (a `limitId`
/// other than `codex`) carries that model on each limit.
pub fn reading(snapshot: &Value) -> Option<Value> {
    let model = model_of(snapshot);
    let limits: Vec<Value> = [("primary", "5h"), ("secondary", "weekly")]
        .into_iter()
        .filter_map(|(slot, kind)| window(&snapshot[slot], kind, model))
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

/// The reading in a `GetAccountRateLimitsResponse`: every limit's snapshot (by id, else the
/// plan's), the plan and credit balance, and `resetCredits: {available, nextExpires?}`.
pub fn account_reading(result: &Value) -> Option<Value> {
    let by_id: Vec<Value> = result["rateLimitsByLimitId"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, s)| {
            let mut s = s.clone();
            if s["limitId"].as_str().is_none_or(str::is_empty) && s.is_object() {
                s["limitId"] = json!(id);
            }
            s
        })
        .collect();
    let snapshots = if by_id.is_empty() {
        vec![result["rateLimits"].clone()]
    } else {
        by_id
    };
    let mut all = Map::new();
    let mut limits = Vec::new();
    for snapshot in &snapshots {
        let Some(r) = reading(snapshot) else {
            continue;
        };
        limits.extend(r["limits"].as_array().cloned().unwrap_or_default());
        for key in ["plan", "balance"] {
            if let Some(v) = r.get(key).filter(|_| !all.contains_key(key)) {
                all.insert(key.to_owned(), v.clone());
            }
        }
    }
    if limits.is_empty() {
        return None;
    }
    all.insert("limits".into(), json!(limits));
    let credits = &result["rateLimitResetCredits"];
    if let Some(available) = credits["availableCount"].as_i64() {
        let mut rc = json!({"available": available});
        let next = credits["credits"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["status"] == "available")
            .filter_map(|c| c["expiresAt"].as_i64())
            .min();
        if let Some(at) = next {
            rc["nextExpires"] = json!(crate::shared::state::iso(at * 1000));
        }
        all.insert("resetCredits".into(), rc);
    }
    Some(Value::Object(all))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_30_day_window_is_monthly() {
        let month = json!({"primary": {"usedPercent": 64, "windowDurationMins": 43200}});
        assert_eq!(
            reading(&month).unwrap()["limits"],
            json!([{"label": "Monthly limit", "kind": "monthly", "percent": 64}])
        );
    }

    #[test]
    fn a_read_gives_every_limit_and_the_reset_credits() {
        let result = json!({
            "rateLimits": {"limitId": "codex", "primary": {"usedPercent": 1}},
            "rateLimitsByLimitId": {
                "codex": {"planType": "plus", "primary": {"usedPercent": 100, "windowDurationMins": 300, "resetsAt": 4_070_908_800_i64}},
                "codex_tide": {"limitName": "Tide", "secondary": {"usedPercent": 40, "windowDurationMins": 10080}}
            },
            "rateLimitResetCredits": {"availableCount": 2, "credits": [
                {"id": "c1", "status": "available", "grantedAt": 1, "expiresAt": 4_071_000_000_i64, "resetType": "codexRateLimits"},
                {"id": "c2", "status": "available", "grantedAt": 1, "expiresAt": 4_070_950_000_i64, "resetType": "codexRateLimits"},
                {"id": "c3", "status": "redeemed", "grantedAt": 1, "expiresAt": 1, "resetType": "codexRateLimits"}
            ]}
        });
        let r = account_reading(&result).unwrap();
        assert_eq!(r["plan"], "plus");
        assert_eq!(r["limits"][0]["label"], "5-hour limit");
        assert_eq!(r["limits"][0]["percent"], 100);
        assert_eq!(r["limits"][1]["model"], "Tide");
        assert_eq!(
            r["resetCredits"],
            json!({"available": 2, "nextExpires": "2099-01-01T11:26:40.000Z"})
        );
        let only_plan = json!({"rateLimits": {"primary": {"usedPercent": 5}}, "rateLimitResetCredits": {"availableCount": 0, "credits": null}});
        let r = account_reading(&only_plan).unwrap();
        assert_eq!(r["resetCredits"], json!({"available": 0}));
        assert!(account_reading(&json!({"rateLimits": {}})).is_none());
    }
}
