//! The shape of a Plan limit reading (CONTEXT.md), the one owner every agent's reader builds it
//! with: a limit `{label, kind, model?, percent, resets?}`, its window's kind and words, and why
//! there is no reading.

use serde_json::{Value, json};

/// Why there is no reading: a status the app shows as text, and its reason.
pub type NoReading = (&'static str, String);

/// One limit as a reading keeps it, `resets` (milliseconds since 1970) as an ISO time.
pub fn limit(
    label: &str,
    kind: &str,
    model: Option<&str>,
    percent: f64,
    resets: Option<i64>,
) -> Value {
    let mut l = json!({"label": label, "kind": kind});
    if let Some(model) = model {
        l["model"] = json!(model);
    }
    l["percent"] = crate::shared::formats::js_json::number(percent);
    if let Some(at) = resets {
        l["resets"] = json!(crate::shared::state::iso(at));
    }
    l
}

/// The window kind an agent's own words name: `weekly` or `daily`; none for any other.
pub fn kind_in(words: &str) -> Option<&'static str> {
    let words = words.to_lowercase();
    if words.contains("week") {
        Some("weekly")
    } else if words.contains("day") || words.contains("daily") {
        Some("daily")
    } else {
        None
    }
}

/// `kind` for a limit of `model`: one model's week is `weekly-model`.
pub fn kind_for<'a>(kind: &'a str, model: Option<&str>) -> &'a str {
    match (kind, model) {
        ("weekly", Some(_)) => "weekly-model",
        _ => kind,
    }
}

/// A window kind in words: `5-hour`, `Daily`, `Weekly`; one Mesa has no word for (`monthly`)
/// keeps its own, capitalised, and one its agent did not name reads `Plan`.
pub fn kind_words(kind: &str) -> String {
    match kind {
        "weekly" | "weekly-model" => "Weekly".to_owned(),
        "daily" => "Daily".to_owned(),
        "5h" => "5-hour".to_owned(),
        "extra-usage" => "Extra usage".to_owned(),
        "" => "Plan".to_owned(),
        _ => crate::shared::text::capitalize::capitalize(kind),
    }
}

/// What a person calls a limit's window: `5-hour`, `Daily`, `Weekly`, or a model's own, `Opus
/// weekly`, `Tide 5-hour`.
pub fn window(limit: &Value) -> String {
    let words = kind_words(limit["kind"].as_str().unwrap_or("5h"));
    match limit["model"].as_str() {
        Some(model) => format!("{model} {}", words.to_lowercase()),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_mesa_has_no_word_for_reads_capitalised_and_an_empty_one_as_plan() {
        assert_eq!(kind_words("monthly"), "Monthly");
        assert_eq!(kind_words("établi"), "Établi");
        assert_eq!(window(&json!({"kind": "", "percent": 50})), "Plan");
    }

    #[test]
    fn a_model_s_window_names_the_model() {
        let of = |kind: &str| window(&json!({"kind": kind, "model": "Tide"}));
        assert_eq!(of("5h"), "Tide 5-hour");
        assert_eq!(of("weekly-model"), "Tide weekly");
        assert_eq!(window(&json!({"kind": "5h"})), "5-hour");
    }
}
