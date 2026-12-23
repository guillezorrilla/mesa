//! The plan limit warning (#1315): an Inbox notice when a limit reaches `usage.limitWarnAt`
//! percent (default 80, 0 off), once per limit per window, for every agent `mesa usage limits`
//! reads, Antigravity included.

use serde_json::Value;

use crate::cli::dispatch::Call;

/// `Sat 6pm`, `Sat 6:30pm`: `utc_ms` on the local clock.
fn clock(utc_ms: i64) -> Option<String> {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let local = crate::shared::local_time::at(utc_ms)?;
    // 1970-01-01 was a Thursday.
    let day = DAYS[(crate::shared::local_time::day_number(utc_ms)? + 4).rem_euclid(7) as usize];
    let hour = match local.hour % 12 {
        0 => 12,
        h => h,
    };
    let half = if local.hour < 12 { "am" } else { "pm" };
    Some(match local.minute {
        0 => format!("{day} {hour}{half}"),
        m => format!("{day} {hour}:{m:02}{half}"),
    })
}

/// One limit's notice: "Claude Opus weekly limit at 82%, resets Sat 6pm".
fn title(agent: &str, limit: &Value) -> String {
    let window = crate::usage::limits::reading::window(limit);
    // A model's name keeps its case; "Weekly" reads "weekly" mid-sentence.
    let window = match limit.get("model").is_some() {
        true => window,
        false => window.to_lowercase(),
    };
    let percent = limit["percent"].as_f64().unwrap_or_default().round();
    let resets = limit["resets"]
        .as_str()
        .and_then(crate::shared::formats::schema::iso_ms)
        .and_then(clock)
        .map(|at| format!(", resets {at}"))
        .unwrap_or_default();
    format!(
        "{} {window} limit at {percent}%{resets}",
        crate::usage::limits::agents::short_name(agent)
    )
}

/// The keys `limit`'s window may have warned under, its own first: agent, limit and the hour it
/// resets, with the hours beside it, as a reset read again can differ by a little and fall in the
/// next hour. No window is shorter than 5 hours, so none of them is another window's.
fn keys(agent: &str, limit: &Value) -> Vec<String> {
    let hour = limit["resets"]
        .as_str()
        .and_then(crate::shared::formats::schema::iso_ms)
        .map(|at| at.div_euclid(3_600_000));
    let hours = hour.map_or(vec![String::new()], |h| {
        [h, h - 1, h + 1].map(|h| h.to_string()).to_vec()
    });
    let label = limit["label"].as_str().unwrap_or_default();
    hours
        .iter()
        .map(|h| crate::notifications::hook_notice::hash20(&format!("limit:{agent}:{label}:{h}")))
        .collect()
}

/// Each plan limit at or over `warn_at` percent as its Inbox notice, once per window (`keys`);
/// extra usage is money past the plan, not a plan limit, and warns of nothing. 0 is off.
pub fn raise(call: &Call, agents: &[Value], warn_at: f64) {
    if warn_at <= 0.0 {
        return;
    }
    for entry in agents {
        let agent = entry["agent"].as_str().unwrap_or_default();
        for limit in entry["limits"].as_array().into_iter().flatten() {
            let percent = limit["percent"].as_f64().unwrap_or_default();
            if percent < warn_at || limit["kind"] == "extra-usage" {
                continue;
            }
            let mut same = keys(agent, limit);
            let fingerprint = same.remove(0);
            // A notice the Inbox cannot write is no reason to fail the read.
            let _ = crate::notifications::inbox::limit_notice(
                call,
                &fingerprint,
                same,
                &title(agent, limit),
                percent,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_reset_that_drifts_between_reads_is_the_same_window() {
        let key = |resets: &str| keys("codex", &json!({"label": "Weekly limit", "resets": resets}));
        let first = key("2026-12-19T17:59:59.000Z");
        assert!(key("2026-12-19T18:00:01.000Z").contains(&first[0]));
        assert!(!key("2026-12-19T23:00:00.000Z").contains(&first[0]));
        assert_eq!(keys("codex", &json!({"label": "Weekly limit"})).len(), 1);
    }

    #[test]
    fn a_notice_names_the_agent_window_percent_and_reset() {
        let opus = json!({"label": "Current week (Opus)", "kind": "weekly-model", "model": "Opus", "percent": 82.4});
        assert_eq!(title("claude", &opus), "Claude Opus weekly limit at 82%");
        let week = json!({"label": "Weekly limit", "kind": "weekly", "percent": 90});
        assert_eq!(title("codex", &week), "Codex weekly limit at 90%");
        let day = json!({"kind": "daily", "percent": 80});
        assert_eq!(title("antigravity", &day), "Antigravity daily limit at 80%");
        // With a reset, its local day and hour.
        let resets = json!({"kind": "5h", "percent": 81, "resets": "2026-12-19T18:00:00.000Z"});
        let said = title("claude", &resets);
        assert!(
            said.starts_with("Claude 5-hour limit at 81%, resets "),
            "{said}"
        );
        assert!(said.ends_with("m"), "{said}");
    }
}
