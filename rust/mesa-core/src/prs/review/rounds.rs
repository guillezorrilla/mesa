//! The review sessions a pull request had, a round each.

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;

pub(crate) type Record = Map<String, Value>;

/// `reviewsOf`: the PR's review sessions in the project, oldest round first, and the newest one
/// not over.
pub(crate) fn reviews_of(
    call: &Call,
    project: &str,
    pr: f64,
) -> Option<(Vec<Record>, Option<Record>)> {
    let dir = crate::profile::context::path(call, "sessions")?;
    let mut all: Vec<Record> =
        crate::sessions::record::store::readable(std::path::Path::new(&dir))?
            .into_iter()
            .filter(|r| {
                r.get("project").and_then(Value::as_str) == Some(project)
                    && r.get("review").and_then(|v| v["pr"].as_f64()) == Some(pr)
            })
            .collect();
    let round = |r: &Record| {
        r.get("review")
            .and_then(|v| v["round"].as_f64())
            .unwrap_or(0.0)
    };
    all.sort_by(|a, b| round(a).total_cmp(&round(b)));
    let live = all
        .iter()
        .rev()
        .find(|r| !crate::sessions::start::open::is_over(r))
        .cloned();
    Some((all, live))
}

/// `roundInProgress`: queued, or its agent working or asking me; not idle and not over.
pub(crate) fn in_progress(r: &Record) -> bool {
    !matches!(
        r["lastState"]["state"].as_str(),
        Some("idle" | "done" | "failed" | "stopped")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prs::review::start::guard_of;
    use serde_json::json;

    #[test]
    fn a_round_is_in_progress_until_idle_or_over() {
        let r = |state: &str| {
            json!({"lastState": {"state": state}})
                .as_object()
                .cloned()
                .unwrap()
        };
        assert!(in_progress(&r("working")));
        assert!(in_progress(&r("queued")));
        assert!(!in_progress(&r("idle")));
        assert!(!in_progress(&r("stopped")));
        assert_eq!(guard_of("codex"), "prompt");
    }
}
