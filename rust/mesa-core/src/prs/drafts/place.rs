//! Where a comment sits, as people read it, and which draft is a review's summary.

use serde_json::Value;

/// SUMMARY_PREFIX: a summary draft's id is its pending review's, marked.
pub const SUMMARY_PREFIX: &str = "review:";

/// buckets.ts `commentPlace`: `path:line` (`path:first-last` for a range, and `(old)` for the old
/// version), the file alone, or the review summary.
pub fn place(c: &Value) -> String {
    match c["path"].as_str().filter(|p| !p.is_empty()) {
        Some(path) => match c["line"].as_f64().filter(|l| *l != 0.0) {
            Some(line) => {
                let n = crate::shared::formats::js_json::number_text;
                let first = c["from"].as_f64().map(|f| format!("{}-", n(f)));
                let old = if c["side"] == "old" { " (old)" } else { "" };
                format!("{path}:{}{}{old}", first.unwrap_or_default(), n(line))
            }
            None => path.to_owned(),
        },
        None => "Review summary".into(),
    }
}

/// Whether a draft's id is that of a GitHub review's summary.
pub(crate) fn is_summary(id: &str) -> bool {
    id.starts_with(SUMMARY_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn places_name_the_line_the_file_or_the_summary() {
        assert_eq!(place(&json!({"path": "a.ts", "line": 3})), "a.ts:3");
        assert_eq!(
            place(&json!({"path": "a.ts", "line": 7, "from": 3, "side": "old"})),
            "a.ts:3-7 (old)"
        );
        assert_eq!(place(&json!({"path": "a.ts", "line": null})), "a.ts");
        assert_eq!(
            place(&json!({"path": null, "line": null})),
            "Review summary"
        );
    }
}
