//! Plan limits (CONTEXT.md): how much of each agent's plan limits is used and when each resets,
//! as the agent last reported it. A Structured session's host keeps each reading it sees in the
//! profile's `usage-limits.json` (private), one per agent, so `mesa usage limits` answers with no
//! session open: Claude Code's `/usage` reply (usage/limits/plan_usage.rs) and Codex's `rateLimits`
//! (usage/limits/codex_snapshot.rs).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::shared::formats::js_json::copy_keys;
use crate::shared::state::{change_object, now_iso};

/// The profile's readings, one per agent.
pub fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("usage-limits.json")
}

/// `reading` kept as `agent`'s newest, from `source` in `session` (if any). A Codex reading
/// replaces only the limits of its own scope (the plan's, or one model's), so each scope's
/// snapshot adds to the others', which keep when they were read as their own `at`.
pub fn record(
    file: &Path,
    agent: &str,
    reading: Value,
    source: &str,
    session: Option<&str>,
) -> Option<()> {
    change_object(file, |all| {
        // A failed read keeps the last numbers (they go stale), noting when it was tried.
        if reading.get("status").is_some()
            && let Some(old) = all.get_mut(agent).filter(|old| old.get("limits").is_some())
        {
            old["triedAt"] = json!(now_iso());
            old["triedStatus"] = reading["status"].clone();
            old["triedReason"] = reading["reason"].clone();
            return Some(());
        }
        let mut next = json!({"at": now_iso(), "source": source});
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
                .map(|mut l| {
                    if l.get("at").is_none() {
                        l["at"] = old["at"].clone();
                    }
                    l
                })
                .collect();
            others.append(&mut limits);
            limits = others;
            copy_keys(old, &mut next, &["plan", "balance"]);
        }
        copy_keys(
            &reading,
            &mut next,
            &["plan", "balance", "status", "reason"],
        );
        if reading.get("status").is_none() {
            next["limits"] = json!(limits);
        }
        all.insert(agent.to_owned(), next);
        Some(())
    })
}

/// What a Structured session's host does with each event its agent prints: a `/usage` reply
/// (Claude Code) or a `rateLimits` snapshot (Codex) kept as the agent's newest reading.
pub fn observe(file: &Path, agent: &str, event: &Value, session: &str) {
    let reading = match agent {
        "claude" => crate::sessions::host::controls::synthetic_text(event)
            .and_then(|text| {
                crate::usage::limits::plan_usage::reading(&text, crate::shared::state::now_ms())
            })
            .map(|r| (r, "/usage")),
        "codex" => crate::usage::limits::codex_snapshot::rate_limits(event)
            .and_then(crate::usage::limits::codex_snapshot::reading)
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
    use crate::shared::state::read_object;

    fn temp() -> PathBuf {
        std::env::temp_dir()
            .join(format!(
                "mesa-limits-{}",
                crate::shared::state::uuid().unwrap_or_default()
            ))
            .join("usage-limits.json")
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
        let mut codex = read_object(&file)["codex"].clone();
        // The plan's limits, read before the model's, say when.
        let older = codex["limits"].as_array_mut().unwrap().iter_mut().take(2);
        for limit in older {
            assert!(limit.as_object_mut().unwrap().remove("at").is_some());
        }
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
        assert_eq!(read_object(&file)["claude"]["limits"][0]["percent"], 5);
        assert_eq!(read_object(&file)["claude"]["source"], "/usage");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
