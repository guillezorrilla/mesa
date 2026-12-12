//! `git insight` (git/insight.ts `readRepositoryInsight`) of a project's root checkout in a
//! profile with no session records, so no session's branch can match a pull request and gh is
//! only asked its version. Records, a git read that fails, or a gh that does not answer in time go
//! to the original.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

pub fn answer(call: &Call, project: &str, checkout: Value) -> Option<ExitCode> {
    if crate::lookups::has_records(call)? {
        return None;
    }
    let root = checkout["path"].as_str()?.to_owned();
    let status = crate::git::status(checkout)?;
    let head = crate::git::git(&root, &["rev-parse", "HEAD"])?.ok()?;
    let head = crate::schema::js_trim(&head).to_owned();
    // worktrees.count: listWorktrees' rows, one per worktree git lists.
    let worktrees = crate::git::worktrees(&root)?.len();
    let recent: Vec<Value> = match status["branch"].as_str() {
        None => Vec::new(),
        Some(branch) => {
            let graph = crate::git::graph(json!({"path": root}), Some(branch))?.ok()?;
            graph["rows"]
                .as_array()?
                .iter()
                .filter_map(|r| r.get("commit"))
                .take(5)
                .map(|c| json!({"oid": c["oid"], "subject": c["subject"], "authoredAt": c["authoredAt"]}))
                .collect()
        }
    };
    let observed = crate::state::now_iso();
    // ghVersion: missing is ENOENT; a failed run is unavailable, its reason kept.
    let version = if crate::which::on_path("gh") {
        let ran = crate::process::run("gh", &["--version"], 5)?;
        Some(
            ran.ok
                .then(|| ran.stdout.split('\n').next().unwrap_or_default().to_owned()),
        )
    } else {
        None
    };
    let mut prs = json!({
        "source": "gh",
        "observedAt": observed,
        "availability": match version {
            None => "missing",
            Some(Some(_)) => "available",
            Some(None) => "unavailable",
        },
        "searched": false,
        "limited": false,
        "matches": [],
    });
    match &version {
        Some(None) => prs["unavailableReason"] = json!("failed"),
        Some(Some(v)) => prs["version"] = json!(v),
        None => {}
    }
    let data = json!({
        "project": project,
        "local": {
            "source": "git",
            "observedAt": observed,
            "checkout": status["checkout"]["path"],
            "branch": status["branch"],
            "head": head,
            "changedFiles": status["changes"].as_array()?.len(),
            "worktrees": worktrees,
            "recent": recent,
        },
        "pullRequests": prs,
    });
    let text = format!(
        "{} {}; {} changed; {} worktrees (git at {observed})\nPRs: {} (gh at {observed})",
        status["branch"].as_str().unwrap_or("(detached)"),
        head.chars().take(7).collect::<String>(),
        data["local"]["changedFiles"],
        worktrees,
        data["pullRequests"]["availability"].as_str()?,
    );
    Some(say_data(call.json, &data, &text))
}
