//! Codex's account calls through a short-lived `codex app-server` (ADR-0038, as orca runs them):
//! `account/rateLimits/read` for its Plan limits and reset credits, and
//! `account/rateLimitResetCredit/consume` to spend one. Codex uses its own login; Mesa never
//! reads its token.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::usage::antigravity_limits::NoReading;

/// orca's short-lived probe: nothing approved, no plugins loaded.
const ARGS: [&str; 5] = [
    "-c",
    "approval_policy=never",
    "-c",
    "features.plugins=false",
    "app-server",
];
/// How long a call may take, its start included.
const CALL_S: u64 = 30;
/// The status of a call Codex never answered: whether it acted is unknown.
pub const NO_ANSWER: &str = "no-answer";

/// `initialize`, `initialized`, then `method` with `params`: its result, or why there is none.
pub fn ask(method: &str, params: Value) -> Result<Value, NoReading> {
    let no_answer = |why: &str| (NO_ANSWER, format!("Codex did not answer: {why}"));
    let mut child = Command::new("codex")
        .args(ARGS)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| ("unavailable", format!("codex did not start: {e}")))?;
    let (tx, rx) = mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let deadline = Instant::now() + Duration::from_secs(CALL_S);
    let mut stdin = child.stdin.take();
    let mut send = |message: Value| {
        stdin
            .as_mut()
            .is_some_and(|s| writeln!(s, "{message}").is_ok())
    };
    let answer = |id: i64| -> Result<Value, NoReading> {
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = rx.recv_timeout(left).map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => no_answer(&format!("no reply in {CALL_S} s")),
                mpsc::RecvTimeoutError::Disconnected => no_answer("it exited"),
            })?;
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if message["id"] != id {
                continue;
            }
            let error = &message["error"];
            return match error["code"].as_i64() {
                None => Ok(message["result"].clone()),
                Some(-32601) => Err((
                    "unavailable",
                    format!("this Codex has no {method}; update Codex"),
                )),
                Some(_) => {
                    let said = error["message"].as_str().unwrap_or("an error").to_owned();
                    let lower = said.to_lowercase();
                    let signed_out = ["401", "unauthorized", "not logged in", "log in", "login"]
                        .iter()
                        .any(|w| lower.contains(w));
                    Err(if signed_out {
                        ("not-signed-in", "Not signed in".into())
                    } else {
                        ("unavailable", said)
                    })
                }
            };
        }
    };
    let client = json!({"name": "mesa", "version": env!("CARGO_PKG_VERSION")});
    let result = if !send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"clientInfo": client}}),
    ) {
        Err(no_answer("its input closed"))
    } else {
        answer(1).and_then(|_| {
            send(json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
            if send(json!({"jsonrpc": "2.0", "id": 2, "method": method, "params": params})) {
                answer(2)
            } else {
                Err(no_answer("its input closed"))
            }
        })
    };
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    result
}

/// The reading in a `GetAccountRateLimitsResponse`: every limit's snapshot (by id, else the
/// plan's), the plan and credit balance, and `resetCredits: {available, nextExpires?}`.
pub fn reading(result: &Value) -> Option<Value> {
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
    let mut reading = Map::new();
    let mut limits = Vec::new();
    for snapshot in &snapshots {
        let Some(r) = crate::usage::plan_limits::codex_reading(snapshot) else {
            continue;
        };
        limits.extend(r["limits"].as_array().cloned().unwrap_or_default());
        for key in ["plan", "balance"] {
            if let Some(v) = r.get(key).filter(|_| !reading.contains_key(key)) {
                reading.insert(key.to_owned(), v.clone());
            }
        }
    }
    if limits.is_empty() {
        return None;
    }
    reading.insert("limits".into(), json!(limits));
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
        reading.insert("resetCredits".into(), rc);
    }
    Some(Value::Object(reading))
}

/// One read now: Codex's limits and reset credits, or why there are none.
pub fn read() -> Result<Value, NoReading> {
    let result = ask("account/rateLimits/read", json!({})).map_err(|(status, reason)| {
        // A read acts on nothing, so one with no answer is simply unavailable.
        (
            if status == NO_ANSWER {
                "unavailable"
            } else {
                status
            },
            reason,
        )
    })?;
    reading(&result).ok_or(("no-data", "Codex's answer named no limit".into()))
}

/// Spends one reset credit under `key`, the attempt's idempotency key: Mesa's outcome word.
/// Codex resets at most once per key, so a retry with the same key never spends a second credit.
pub fn consume(key: &str) -> Result<&'static str, NoReading> {
    let result = ask(
        "account/rateLimitResetCredit/consume",
        json!({"idempotencyKey": key}),
    )?;
    match result["outcome"].as_str() {
        Some("reset") => Ok("reset"),
        Some("nothingToReset") => Ok("nothing-eligible"),
        Some("noCredit") => Ok("no-credit"),
        Some("alreadyRedeemed") => Ok("already-applied"),
        other => Err((
            "unavailable",
            format!(
                "Codex answered an outcome Mesa does not know: {}",
                other.unwrap_or("none")
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let r = reading(&result).unwrap();
        assert_eq!(r["plan"], "plus");
        assert_eq!(r["limits"][0]["label"], "5-hour limit");
        assert_eq!(r["limits"][0]["percent"], 100);
        assert_eq!(r["limits"][1]["model"], "Tide");
        assert_eq!(
            r["resetCredits"],
            json!({"available": 2, "nextExpires": "2099-01-01T11:26:40.000Z"})
        );
        let only_plan = json!({"rateLimits": {"primary": {"usedPercent": 5}}, "rateLimitResetCredits": {"availableCount": 0, "credits": null}});
        let r = reading(&only_plan).unwrap();
        assert_eq!(r["resetCredits"], json!({"available": 0}));
        assert!(reading(&json!({"rateLimits": {}})).is_none());
    }
}
