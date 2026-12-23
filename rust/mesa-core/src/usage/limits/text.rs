//! `mesa usage limits`' answer as text: a line per agent's entry (usage/limits/entries.rs).

use serde_json::Value;

/// `2h 10m`, `3d 4h`, `5m`: how long `secs` is, to the minute.
fn in_words(secs: i64) -> String {
    let (d, h, m) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m}m"),
        _ => format!("{d}d {h}h"),
    }
}

/// One agent's line: its limits, or why it has none.
pub fn line(e: &Value) -> String {
    let name = e["name"].as_str().unwrap_or_default();
    let plan = e["plan"]
        .as_str()
        .map(|p| format!(" ({p})"))
        .unwrap_or_default();
    let limits: Vec<String> = e["limits"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| {
            let resets = l["resetsIn"]
                .as_i64()
                .map(|s| format!(", resets in {}", in_words(s)))
                .unwrap_or_default();
            let older = l.get("at").map_or("", |_| " (from an earlier read)");
            format!(
                "{} {}%{resets}{older}",
                l["label"].as_str().unwrap_or_default(),
                crate::shared::formats::js_json::number_text(
                    l["percent"].as_f64().unwrap_or_default()
                )
            )
        })
        .collect();
    let said = match e["status"].as_str() {
        Some(status) => e["reason"]
            .as_str()
            .map_or_else(|| status.to_owned(), |r| format!("{status}: {r}")),
        None if e["stale"] == true => format!("{} (stale)", limits.join("; ")),
        None => limits.join("; "),
    };
    let from = match e["source"].as_str() {
        Some("poll") => " (polled)",
        Some("/usage" | "rateLimits") => " (from a session)",
        Some(s) if s.starts_with("agy") => " (from agy)",
        _ => "",
    };
    let passed: Vec<&str> = e["resetSince"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let passed = match passed.is_empty() || e.get("status").is_some() {
        true => String::new(),
        false => format!("; reset since: {}", passed.join(", ")),
    };
    let poll = e["poll"]["reason"]
        .as_str()
        .map(|r| format!("; poll failed: {r}"))
        .unwrap_or_default();
    format!("{name}{plan}: {said}{from}{passed}{poll}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_agent_s_line_names_each_limit_and_its_reset() {
        let entry = json!({"name": "Claude Code", "source": "/usage", "stale": false, "limits": [
            {"label": "Current session", "percent": 20, "resetsIn": 7800},
            {"label": "Current week (all models)", "percent": 61},
            {"label": "Extra usage", "percent": 100}
        ]});
        assert_eq!(
            line(&entry),
            "Claude Code: Current session 20%, resets in 2h 10m; Current week (all models) 61%; Extra usage 100% (from a session)"
        );
        let kept = json!({"name": "Codex", "source": "rateLimits", "resetSince": ["5-hour"], "limits": [
            {"label": "Weekly limit (Tide)", "percent": 30, "at": "2026-12-15T10:00:00.000Z"}
        ]});
        assert_eq!(
            line(&kept),
            "Codex: Weekly limit (Tide) 30% (from an earlier read) (from a session); reset since: 5-hour"
        );
        assert_eq!(in_words(3 * 86_400 + 4 * 3600 + 59), "3d 4h");
    }
}
