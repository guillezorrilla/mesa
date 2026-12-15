//! The one place that recognises a turn that ended on a usage limit (#1314), per agent, with
//! when the limit resets. Claude Code says it in its turn's last message (its `Stop` or
//! `StopFailure` hook's `last_assistant_message`); claude 2.1.347 writes `You've hit your
//! limit`, `You've hit your session limit`, `You've hit your usage limit`, each with `· resets
//! <when>` (as `/usage` writes a reset), and older ones `5-hour limit reached ∙ resets 2pm` or
//! `Claude usage limit reached. Your limit will reset at 5pm`. Codex says it in a `rateLimits`
//! snapshot: a window at 100%, or `rateLimitReachedType` set.

use serde_json::{Value, json};

/// A session record's `limited` mark: when its turn ended on a limit, and when that resets.
pub fn mark(resets: Option<i64>) -> Value {
    let mut m = json!({"at": crate::shared::state::now_iso()});
    if let Some(resets) = resets {
        m["resets"] = json!(crate::shared::state::iso(resets));
    }
    m
}

/// Whether one part of a message (`You've hit your session limit`) says a limit was hit.
fn hit(part: &str) -> bool {
    let part = part.trim().replace('\u{2019}', "'");
    let lower = part.to_lowercase();
    // Only an agent's own limit: `5-hour limit reached`, not `Retry limit reached`.
    let reached = lower.strip_suffix(" limit reached").is_some_and(|what| {
        let what = what.trim_start_matches("claude ");
        ["usage", "session", "weekly", "5-hour", "opus", "sonnet"].contains(&what)
    });
    (lower.starts_with("you've hit your ") && lower.ends_with(" limit")) || reached
}

/// Whether a Claude Code turn ended on a usage limit, from its hook's `error` (`rate_limit` on a
/// `StopFailure`) or its last message: `Some(resets)` when it did.
pub fn claude_turn(error: Option<&str>, said: Option<&str>, now_ms: i64) -> Option<Option<i64>> {
    let read = said.and_then(|s| claude(s, now_ms));
    read.or_else(|| (error == Some("rate_limit")).then_some(None))
}

/// Claude Code's limit message: `Some(resets)` (when it names when, in milliseconds since 1970)
/// for one, none for any other text.
pub fn claude(text: &str, now_ms: i64) -> Option<Option<i64>> {
    let text = text.trim();
    let first = text.split(['\u{b7}', '\u{2219}', '.', '\n']).next()?;
    if !hit(first) {
        return None;
    }
    let resets = ["resets ", "reset at "].iter().find_map(|word| {
        let (_, when) = text.split_once(word)?;
        let when = when
            .split(['\u{b7}', '\u{2219}', '\n'])
            .next()?
            .trim()
            .trim_end_matches('.');
        crate::usage::plan_usage::resets_at(when, now_ms)
    });
    Some(resets)
}

/// A Codex `rateLimits` snapshot that says a limit is hit: `Some(resets)`, when the last full
/// window resets (a turn can go on only once each has); none while none is full.
pub fn codex(snapshot: &Value) -> Option<Option<i64>> {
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

    fn at(iso: &str) -> i64 {
        crate::shared::schema::iso_ms(iso).unwrap()
    }

    #[test]
    fn claude_limit_messages_and_their_resets() {
        let now = at("2026-11-16T16:00:00.000Z");
        let two = Some(Some(at("2026-11-16T22:00:00.000Z")));
        assert_eq!(
            claude("You've hit your limit \u{b7} resets 2pm (Etc/GMT+8)", now),
            two
        );
        assert_eq!(
            claude(
                "You\u{2019}ve hit your session limit \u{b7} resets 2pm (Etc/GMT+8)",
                now
            ),
            two
        );
        assert_eq!(
            claude("5-hour limit reached \u{2219} resets 2pm (Etc/GMT+8)", now),
            two
        );
        assert_eq!(
            claude(
                "Claude usage limit reached. Your limit will reset at 2pm (Etc/GMT+8).",
                now
            ),
            two
        );
        assert_eq!(claude("You've hit your weekly limit", now), Some(None));
        assert_eq!(claude("Done. The limit tests pass.", now), None);
        assert_eq!(claude("Retry limit reached", now), None);
        assert_eq!(claude_turn(Some("rate_limit"), Some(""), now), Some(None));
        assert_eq!(
            claude_turn(Some("server_error"), Some("Overloaded"), now),
            None
        );
        assert_eq!(
            claude(
                "I raised the rate limit reached alert threshold.\nresets 2pm",
                now
            ),
            None
        );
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
