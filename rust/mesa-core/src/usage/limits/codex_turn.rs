//! Recognises a Codex turn that ended on a usage limit (#1314), with when the limit resets: Codex
//! says it in its `rateLimits` snapshots, a window at 100% or `rateLimitReachedType` set.

use serde_json::Value;

/// The `rateLimits` snapshots of a Codex turn, the newest per limit (the plan's, and each
/// model's), as a session's host sees them.
#[derive(Clone, Default)]
pub struct CodexTurn(Vec<Value>);

impl CodexTurn {
    /// Keeps `snapshot` as its limit's newest. Codex's updates are sparse: a window it leaves out
    /// is as it was.
    pub fn saw(&mut self, snapshot: &Value) {
        let of = |s: &Value| {
            let id = s["limitId"].as_str().filter(|i| !i.is_empty());
            id.unwrap_or("codex").to_owned()
        };
        let mut next = snapshot.clone();
        if let Some(at) = self.0.iter().position(|s| of(s) == of(snapshot)) {
            let old = self.0.remove(at);
            for slot in ["primary", "secondary"] {
                if next[slot].is_null() {
                    next[slot] = old[slot].clone();
                }
            }
        }
        self.0.push(next);
    }

    /// The turn, on `model`, ended: `Some(resets)` when the plan's limit or that model's own is
    /// hit (another model's stops nothing here), and the next turn starts with none.
    pub fn ended(&mut self, model: &str) -> Option<Option<i64>> {
        let slug = |name: &str| name.trim().to_lowercase().replace([' ', '_'], "-");
        let hits: Vec<Option<i64>> = std::mem::take(&mut self.0)
            .iter()
            .filter(|s| {
                crate::usage::limits::codex_snapshot::model_of(s)
                    .is_none_or(|of| slug(of) == slug(model))
                    || s["limitId"]
                        .as_str()
                        .is_some_and(|id| slug(id) == slug(model))
            })
            .filter_map(codex)
            .collect();
        (!hits.is_empty()).then(|| hits.into_iter().flatten().max())
    }
}

/// A Codex `rateLimits` snapshot that says a limit is hit: `Some(resets)`, when the last full
/// window resets (a turn can go on only once each has); none while none is full.
fn codex(snapshot: &Value) -> Option<Option<i64>> {
    let full: Vec<&Value> = ["primary", "secondary"]
        .iter()
        .map(|slot| &snapshot[*slot])
        .filter(|w| w["usedPercent"].as_f64().is_some_and(|p| p >= 100.0))
        .collect();
    let reached = snapshot["rateLimitReachedType"].is_string();
    if full.is_empty() && !reached {
        return None;
    }
    Some(
        full.iter()
            .filter_map(|w| w["resetsAt"].as_f64())
            .map(|s| (s * 1000.0) as i64)
            .max(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_codex_turn_is_limited_by_the_plan_s_limit_or_its_own_model_s() {
        let plan = |percent: i64| json!({"limitId": "codex", "primary": {"usedPercent": percent, "resetsAt": 1_800_000_000}});
        let tide = |percent: i64| json!({"limitId": "codex_tide", "limitName": "GPT Tide", "primary": {"usedPercent": percent, "resetsAt": 1_800_003_600}});
        let ended = |snapshots: &[Value], model: &str| {
            let mut turn = CodexTurn::default();
            snapshots.iter().for_each(|s| turn.saw(s));
            let hit = turn.ended(model);
            assert_eq!(turn.ended(model), None, "a turn's limits are its own");
            hit
        };
        // Another model's later snapshot neither hides the plan's limit nor marks this session.
        assert_eq!(
            ended(&[plan(100), tide(5)], "gpt-cove"),
            Some(Some(1_800_000_000_000))
        );
        assert_eq!(ended(&[plan(40), tide(100)], "gpt-cove"), None);
        assert_eq!(
            ended(&[tide(100), plan(40)], "gpt-tide"),
            Some(Some(1_800_003_600_000))
        );
        // The newest of one limit counts, and a window left out is as it was.
        assert_eq!(ended(&[plan(100), plan(3)], "gpt-cove"), None);
        let sparse = json!({"limitId": "codex", "primary": null, "credits": null});
        assert!(ended(&[plan(100), sparse], "gpt-cove").is_some());
    }

    #[test]
    fn a_codex_snapshot_with_a_full_window_is_a_limit() {
        let full = json!({"primary": {"usedPercent": 100, "resetsAt": 1_800_000_000},
            "secondary": {"usedPercent": 100, "resetsAt": 1_800_003_600}});
        assert_eq!(codex(&full), Some(Some(1_800_003_600_000)));
        assert_eq!(codex(&json!({"primary": {"usedPercent": 99}})), None);
        assert_eq!(
            codex(&json!({"rateLimitReachedType": "rate_limit_reached"})),
            Some(None)
        );
    }
}
