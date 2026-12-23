//! Each installed agent's entry in `mesa usage limits`' answer (#1314): its newest reading with when
//! each limit resets and which is tightest, or a `status` saying why it has none, never zero. A
//! limit whose reset has passed since its reading has no known percent: it is named in
//! `resetSince` and is no longer one of the `limits`.

use serde_json::{Map, Value, json};

use crate::shared::formats::js_json::copy_keys;

/// A reading older than this is marked `stale`.
const STALE_MS: i64 = 30 * 60_000;

/// The limit closest to full: the highest percent, then the soonest reset. Extra usage is money
/// past the plan, not a plan limit, so it is never the tightest.
fn tightest(limits: &[Value]) -> Option<&Value> {
    let plan = limits.iter().filter(|l| l["kind"] != "extra-usage");
    plan.max_by(|a, b| {
        let percent = |l: &Value| l["percent"].as_f64().unwrap_or_default();
        let resets = |l: &Value| l["resetsIn"].as_i64().unwrap_or(i64::MAX);
        percent(a)
            .total_cmp(&percent(b))
            .then(resets(b).cmp(&resets(a)))
    })
}

/// One agent's answer at `now`: its reading with each limit's `resetsIn` seconds and its
/// `tightest`; with none, `missing` (its `status` and `reason`), or a failed read's. A read that
/// failed since the numbers were taken is its `poll`.
fn entry(agent: &str, reading: Option<&Value>, missing: &Value, now: i64) -> Value {
    let mut e = json!({"agent": agent, "name": crate::usage::limits::agents::name(agent)});
    let Some(r) = reading else {
        copy_keys(missing, &mut e, &["status", "reason"]);
        return e;
    };
    if r.get("status").is_some() {
        copy_keys(r, &mut e, &["status", "reason", "at"]);
        return e;
    }
    let figures = [
        "plan",
        "balance",
        "balanceAt",
        "resetCredits",
        "at",
        "source",
        "session",
    ];
    copy_keys(r, &mut e, &figures);
    if let Some(status) = r.get("triedStatus") {
        e["poll"] = json!({"status": status});
        if let Some(reason) = r["triedReason"].as_str() {
            e["poll"]["reason"] = json!(reason);
        }
    }
    let at = r["at"]
        .as_str()
        .and_then(crate::shared::formats::schema::iso_ms);
    e["stale"] = json!(at.is_none_or(|at| now - at > STALE_MS));
    let (mut limits, mut passed) = (Vec::new(), Vec::new());
    for l in r["limits"].as_array().into_iter().flatten() {
        let mut l = l.clone();
        l["window"] = json!(crate::usage::limits::reading::window(&l));
        if let Some(resets) = l["resets"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_ms)
        {
            if resets <= now {
                passed.push(l["window"].clone());
                continue;
            }
            l["resetsIn"] = json!((resets - now) / 1000);
        }
        limits.push(l);
    }
    if !passed.is_empty() {
        if limits.is_empty() {
            e["status"] = json!("no-data");
            e["reason"] = json!("Reset since the last reading");
        }
        e["resetSince"] = json!(passed);
    }
    if let Some(t) = tightest(&limits) {
        e["tightest"] = t.clone();
    }
    e["limits"] = json!(limits);
    e
}

/// Each installed agent's entry (its id, and its `missing` status), tightest limit first; those
/// with no numbers last, in Mesa's order.
pub fn entries(readings: &Map<String, Value>, installed: &[(&str, Value)], now: i64) -> Vec<Value> {
    let mut all: Vec<Value> = installed
        .iter()
        .map(|(agent, missing)| entry(agent, readings.get(*agent), missing, now))
        .collect();
    let percent = |e: &Value| e["tightest"]["percent"].as_f64().unwrap_or(-1.0);
    all.sort_by(|a, b| percent(b).total_cmp(&percent(a)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_past_its_reset_is_named_and_has_no_percent() {
        let now = crate::shared::formats::schema::iso_ms("2026-11-16T16:00:00.000Z").unwrap();
        let five = json!({"label": "5-hour limit", "kind": "5h", "percent": 100, "resets": "2026-11-16T15:59:00.000Z"});
        let week = json!({"label": "Weekly limit", "kind": "weekly", "percent": 40, "resets": "2026-11-18T16:00:00.000Z"});
        let read = |limits: Value| {
            let reading =
                json!({"at": "2026-11-16T15:50:00.000Z", "source": "poll", "limits": limits});
            entry("codex", Some(&reading), &Value::Null, now)
        };
        let some = read(json!([five, week]));
        assert_eq!(some["tightest"]["label"], "Weekly limit");
        assert_eq!(some["limits"].as_array().unwrap().len(), 1);
        assert_eq!(some["resetSince"], json!(["5-hour"]));
        assert!(some.get("status").is_none());
        let none = read(json!([five]));
        assert!(none.get("tightest").is_none());
        assert_eq!(none["limits"], json!([]));
        assert_eq!(none["status"], "no-data");
        assert_eq!(none["reason"], "Reset since the last reading");
    }

    #[test]
    fn agents_come_tightest_first_and_none_reads_as_zero() {
        let now = crate::shared::formats::schema::iso_ms("2026-11-16T16:00:00.000Z").unwrap();
        let readings = json!({
            "claude": {"at": "2026-11-16T15:50:00.000Z", "source": "/usage", "limits": [
                {"label": "Current session", "kind": "5h", "percent": 20, "resets": "2026-11-16T18:10:00.000Z"},
                {"label": "Current week (all models)", "kind": "weekly", "percent": 61},
                {"label": "Extra usage", "kind": "extra-usage", "percent": 100}
            ]},
            "codex": {"at": "2026-11-16T15:00:00.000Z", "source": "rateLimits", "limits": [
                {"label": "5-hour limit", "kind": "5h", "percent": 80}
            ]}
        });
        let both = [("claude", Value::Null), ("codex", Value::Null)];
        let all = entries(readings.as_object().unwrap(), &both, now);
        assert_eq!(all[0]["agent"], "codex");
        assert_eq!(all[0]["stale"], true);
        assert_eq!(all[1]["tightest"]["label"], "Current week (all models)");
        assert_eq!(all[1]["limits"][0]["resetsIn"], 7800);
        assert_eq!(all[1]["stale"], false);
        let none = entries(
            &Map::new(),
            &[("claude", json!({"status": "no-data"}))],
            now,
        );
        assert_eq!(
            none,
            [json!({"agent": "claude", "name": "Claude Code", "status": "no-data"})]
        );
        let failed = json!({"antigravity": {"at": "2026-11-16T15:55:00.000Z", "status": "not-signed-in", "reason": "agy is not signed in; run agy login"}});
        let failed = entries(
            failed.as_object().unwrap(),
            &[("antigravity", Value::Null)],
            now,
        );
        assert_eq!(failed[0]["status"], "not-signed-in");
        assert!(failed[0].get("limits").is_none());
    }
}
