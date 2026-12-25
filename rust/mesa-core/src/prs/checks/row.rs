//! One check of a pull request's head as `mesa prs` gives it, from what each provider says of it,
//! and how a list of them is ordered and summed up.

use serde_json::{Value, json};

use crate::prs::reach::github::text;

/// `orderChecks`: failing, pending, passing, skipped; by name within.
pub(in crate::prs) fn order_checks(mut checks: Vec<Value>) -> Vec<Value> {
    let rank = |c: &Value| {
        ["failing", "pending", "passing", "skipped"]
            .iter()
            .position(|s| c["state"] == *s)
    };
    checks.sort_by(|a, b| {
        rank(a).cmp(&rank(b)).then_with(|| {
            crate::shared::text::collate::locale_cmp(
                a["name"].as_str().unwrap_or_default(),
                b["name"].as_str().unwrap_or_default(),
            )
        })
    });
    checks
}

/// A check with its link when it is one plain HTTPS link (`checkLink`).
pub(in crate::prs) fn check(name: &str, state: &str, url: Option<&str>) -> Value {
    let mut c = json!({"name": name, "state": state});
    if let Some(url) =
        url.filter(|u| !u.is_empty() && crate::shared::formats::https_url::https_url(u))
    {
        c["url"] = json!(url);
    }
    c
}

/// One context of a GitHub commit's rollup (a check run or a commit status) as a check.
pub(in crate::prs) fn github_check(c: &Value) -> Option<Value> {
    let (name, word, url) = if c["__typename"] == "CheckRun" {
        let done = c["status"] == "COMPLETED";
        let word = if done { c["conclusion"].as_str() } else { None };
        (text(c, "name")?, word, c["detailsUrl"].as_str())
    } else {
        (
            text(c, "context")?,
            c["state"].as_str(),
            c["targetUrl"].as_str(),
        )
    };
    Some(check(&name, github_state(word), url))
}

/// GitHub's word for one check run or commit status as a check's state; none is one still running.
pub(in crate::prs) fn github_state(word: Option<&str>) -> &'static str {
    match word.unwrap_or_default() {
        "SUCCESS" | "NEUTRAL" => "passing",
        "FAILURE" | "ERROR" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => "failing",
        "CANCELLED" | "SKIPPED" | "STALE" => "skipped",
        _ => "pending",
    }
}

/// GitHub's own word for all of a commit's checks; null with none.
pub(in crate::prs) fn github_rollup(word: Option<&str>) -> Value {
    match word {
        Some("SUCCESS") => json!("passing"),
        Some("FAILURE" | "ERROR") => json!("failing"),
        Some("PENDING" | "EXPECTED") => json!("pending"),
        _ => Value::Null,
    }
}

/// One of a Bitbucket commit's build statuses as a check.
pub(in crate::prs) fn bitbucket_check(s: &Value) -> Value {
    let name = s["name"].as_str().or(s["key"].as_str()).unwrap_or("status");
    let state = match s["state"].as_str() {
        Some("SUCCESSFUL") => "passing",
        Some("FAILED" | "STOPPED") => "failing",
        _ => "pending",
    };
    check(name, state, s["url"].as_str())
}

/// `rollUp`: one failing fails them, one running keeps them pending; null with none.
pub(in crate::prs) fn rolled_up(checks: &[Value]) -> Value {
    let has = |state: &str| checks.iter().any(|c| c["state"] == state);
    if checks.is_empty() {
        Value::Null
    } else if has("failing") {
        json!("failing")
    } else if has("pending") {
        json!("pending")
    } else {
        json!("passing")
    }
}
