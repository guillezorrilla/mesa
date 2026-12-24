//! `git insight` (git/insight.ts `readRepositoryInsight`) of a project's root checkout: its git
//! facts, and the pull requests gh lists whose head branch a session of the project works on
//! (git/pull_requests.rs), with core's errors for a record or a git read that fails.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

pub fn answer(call: &Call, project: &str, checkout: Value) -> Option<ExitCode> {
    // worktreeCount's store.list() throws on a record that does not read (beside git's reads,
    // which settle first is the original's); the sessions holding a branch of this project's.
    let json = call.json;
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records = match crate::sessions::record::store::listed(std::path::Path::new(&sessions)) {
        Ok(records) => records,
        Err(failure) => return Some(failure.answer(json)),
    };
    let mut branches: Vec<(String, Vec<String>)> = Vec::new();
    for r in records {
        let r = Value::Object(r);
        for (p, w) in crate::sessions::record::holders::held(&r) {
            let Some(branch) = w["branch"]
                .as_str()
                .filter(|b| p == project && !b.is_empty())
            else {
                continue;
            };
            let id = r["id"].as_str().unwrap_or_default().to_owned();
            match branches.iter_mut().find(|(b, _)| b == branch) {
                Some((_, ids)) => ids.push(id),
                None => branches.push((branch.to_owned(), vec![id])),
            }
        }
    }
    // A resolved checkout always has its path.
    let root = checkout["path"].as_str().unwrap_or_default().to_owned();
    let status = crate::git::command::status(checkout)?;
    let head = match crate::git::command::command(&root, &["rev-parse", "HEAD"], 5) {
        Ok(ran) if ran.ok => crate::shared::formats::schema::js_trim(&ran.stdout).to_owned(),
        Ok(ran) => {
            let message = format!("cannot read Git HEAD: {}", ran.detail().unwrap_or_default());
            return Some(crate::cli::output::usage_error(json, &message));
        }
        Err(failed) => return Some(failed.print(json)),
    };
    // worktrees.count: listWorktrees' rows, one per worktree git lists.
    let worktrees = match crate::worktrees::list::listing(&root) {
        Ok(listed) => listed.len(),
        Err(failed) => return Some(failed.print(json)),
    };
    let recent: Vec<Value> = match status["branch"].as_str() {
        None => Vec::new(),
        Some(branch) => {
            let of = crate::git::history::log::Of {
                branch: Some(branch),
                ..Default::default()
            };
            let graph = match crate::git::history::log::graph(json!({"path": root}), &of)? {
                Ok(graph) => graph,
                Err((code, message)) => {
                    return Some(crate::cli::output::fail(json, code, &message));
                }
            };
            graph["rows"]
                .as_array()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .filter_map(|r| r.get("commit"))
                .take(5)
                .map(|c| json!({"oid": c["oid"], "subject": c["subject"], "authoredAt": c["authoredAt"]}))
                .collect()
        }
    };
    let observed = crate::shared::state::now_iso();
    // ghVersion: missing is ENOENT; a failed run, or one past its time, is unavailable, its
    // reason kept.
    let mut reason = "failed";
    let version = if crate::shared::programs::which::on_path("gh") {
        match crate::shared::process::run("gh", &["--version"], 5) {
            Some(ran) => Some(
                ran.ok
                    .then(|| ran.stdout.split('\n').next().unwrap_or_default().to_owned()),
            ),
            None => {
                reason = "timeout";
                Some(None)
            }
        }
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
        Some(None) => prs["unavailableReason"] = json!(reason),
        Some(Some(v)) => prs["version"] = json!(v),
        None => {}
    }
    // A branch to match and a gh that answers: its pull requests, matched by branch name.
    if !branches.is_empty() && matches!(version, Some(Some(_))) {
        prs["availability"] = json!("unavailable");
        prs["searched"] = json!(true);
        match crate::git::pull_requests::list(&root) {
            Err(reason) => prs["unavailableReason"] = json!(reason),
            Ok((listed, limited)) => {
                prs["availability"] = json!("available");
                prs["observedAt"] = json!(crate::shared::state::now_iso());
                prs["limited"] = json!(limited);
                let matches: Vec<Value> =
                    crate::git::pull_requests::match_branches(&listed, &branches)
                        .into_iter()
                        .map(|(pr, ids)| {
                            json!({
                                "number": pr["number"],
                                "title": pr["title"],
                                "url": pr["url"],
                                "state": pr["state"],
                                "isDraft": pr["isDraft"],
                                "branch": pr["headRefName"],
                                "updatedAt": pr["updatedAt"],
                                "mergedAt": pr["mergedAt"],
                                "closedAt": pr["closedAt"],
                                "sessionIds": ids,
                                "linkedBy": "branch-name",
                            })
                        })
                        .collect();
                prs["matches"] = Value::Array(matches);
            }
        }
    }
    let data = json!({
        "project": project,
        "local": {
            "source": "git",
            "observedAt": observed,
            "checkout": status["checkout"]["path"],
            "branch": status["branch"],
            "head": head,
            "changedFiles": status["changes"].as_array().map_or(0, Vec::len),
            "worktrees": worktrees,
            "recent": recent,
        },
        "pullRequests": prs,
    });
    let mut lines = vec![
        format!(
            "{} {}; {} changed; {} worktrees (git at {observed})",
            status["branch"].as_str().unwrap_or("(detached)"),
            head.chars().take(7).collect::<String>(),
            data["local"]["changedFiles"],
            worktrees,
        ),
        format!(
            "PRs: {} (gh at {})",
            s(&data["pullRequests"]["availability"]),
            s(&data["pullRequests"]["observedAt"])
        ),
    ];
    for pr in data["pullRequests"]["matches"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let ids: Vec<&str> = pr["sessionIds"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(Value::as_str)
            .collect();
        lines.push(format!(
            "#{} {} {} [{}] {}",
            pr["number"],
            s(&pr["state"]),
            s(&pr["branch"]),
            ids.join(", "),
            s(&pr["url"])
        ));
    }
    if data["pullRequests"]["limited"] == true {
        lines.push("Only the latest 100 PRs were checked.".into());
    }
    let text = lines.join("\n");
    Some(say_data(json, &data, &text))
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
