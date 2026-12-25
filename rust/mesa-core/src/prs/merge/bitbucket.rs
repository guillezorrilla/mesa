//! A merge on Bitbucket: what the target branch allows and the merge checks wait for, and `twg`'s
//! merge, which cannot be held to a head.

use serde_json::Value;

use super::method::{Method, in_words};
use super::rules::{Rules, State};
use crate::impact::report::counted;
use crate::prs::checks::row::{bitbucket_check, rolled_up};
use crate::prs::queue::bitbucket::conflict;
use crate::prs::reach::bitbucket::{run_within, twg};
use crate::prs::reach::failure::ReadFailure;

const SECONDS: u64 = 20;
/// How long `twg` waits for Bitbucket to be through with a merge.
const WAIT: u64 = 90;

pub(super) fn state(repo: &str, n: &str) -> Result<State, ReadFailure> {
    let args = ["bitbucket", "pull-requests", "get", n, "--statuses"];
    let pr = twg(&[&args[..], &["--repo", repo]].concat())?;
    let text = |v: &Value| v.as_str().map(str::to_owned).ok_or(("invalid-data", None));
    let state = match pr["state"].as_str() {
        Some("OPEN") => "open",
        Some("MERGED") => "merged",
        Some("DECLINED" | "SUPERSEDED") => "closed",
        _ => return Err(("invalid-data", None)),
    };
    let base = text(&pr["destination"]["branch"]["name"])?;
    let (rules, conflicts) = match state {
        "open" => std::thread::scope(|s| {
            let conflicts = s.spawn(|| conflict(repo, n));
            let rules = rules(repo, n, &base, pr["draft"] == true);
            (rules, conflicts.join().unwrap_or_default())
        }),
        _ => (Rules::default(), None),
    };
    // twg gives an empty list for what it could not read, and names it here.
    let mut failures = pr["_failures"].as_array().into_iter().flatten();
    let checks = match failures.any(|f| f["operation"] == "pull request statuses") {
        true => return Err(("failed", Some("its checks could not be read".into()))),
        false => pr["_statuses"].as_array().into_iter().flatten(),
    };
    let checks: Vec<Value> = checks.map(bitbucket_check).collect();
    Ok(State {
        state: state.into(),
        mergeable: match conflicts {
            Some(true) => "conflicting",
            Some(false) => "mergeable",
            None => "unknown",
        }
        .into(),
        checks: rolled_up(&checks),
        head: head_of(&pr)?,
        url: text(&pr["links"]["html"]["href"])?,
        rules,
    })
}

fn head_of(pr: &Value) -> Result<String, ReadFailure> {
    let hash = pr["source"]["commit"]["hash"].as_str();
    hash.map(str::to_owned).ok_or(("invalid-data", None))
}

/// The head pull request `n` has now.
pub(super) fn head(repo: &str, n: &str) -> Result<String, ReadFailure> {
    head_of(&twg(&[
        "bitbucket",
        "pull-requests",
        "get",
        n,
        "--repo",
        repo,
    ])?)
}

/// What the target branch `base` allows, and what the merge checks of pull request `n` say.
pub(in crate::prs) fn rules(repo: &str, n: &str, base: &str, draft: bool) -> Rules {
    let (branch, checks) = std::thread::scope(|s| {
        let branch = s.spawn(|| branch(repo, base));
        let checks = mergeability(repo, n);
        (branch.join().unwrap_or_default(), checks)
    });
    let mut rules = checks.map_or_else(Rules::default, |checks| Rules {
        may: may_merge(&checks),
        blocked: Some(blocked(&checks, draft)),
        ..Rules::default()
    });
    let Some(branch) = branch else {
        return rules;
    };
    rules.methods = branch["merge_strategies"].as_array().map(|all| {
        let mut methods = Vec::from(Method::ALL);
        methods.retain(|m| {
            all.iter()
                .any(|s| s.as_str() == m.strategy() && s.is_string())
        });
        methods
    });
    if let Some(usual) = branch["default_merge_strategy"].as_str() {
        rules.method = Method::of_strategy(usual);
        rules.elsewhere = rules.method.is_none().then(|| in_words(usual));
    }
    rules
}

/// The branch named `base`, which twg finds by part of a name, the last pushed to first.
/// shortcut: 500 of them; ask for the branch by its name once twg can.
fn branch(repo: &str, base: &str) -> Option<Value> {
    let query = format!("--query={base}");
    let args = ["bitbucket", "branch", "query", &query, "--limit", "500"];
    let found = run_within(&[&args[..], &["--repo", repo]].concat(), SECONDS)?.ok()?;
    let mut found = found.as_array()?.iter();
    found.find(|b| b["name"] == base).cloned()
}

/// The merge checks, without the slow one for conflicts, which are read apart.
fn mergeability(repo: &str, n: &str) -> Option<Vec<Value>> {
    let args = ["bitbucket", "pull-requests", "mergeability", n];
    let less = ["--exclude-git-mergeability-check", "--repo", repo];
    let read = run_within(&[&args[..], &less].concat(), SECONDS)?.ok()?;
    read.as_array().cloned()
}

/// The check for whether I may merge.
const PERMISSION: &str = "current_user_permission_check";

fn may_merge(checks: &[Value]) -> Option<bool> {
    let mine = checks.iter().find(|c| c["type"] == PERMISSION)?;
    match (mine["status"].as_str()?, mine["blocking"] == true) {
        (_, true) => Some(false),
        ("PASSED", _) => Some(true),
        _ => None,
    }
}

/// What the merge checks wait for, a sentence each.
fn blocked(checks: &[Value], draft: bool) -> Vec<String> {
    let mut why = Vec::new();
    if draft {
        why.push("It is still a draft.".to_owned());
    }
    let told = [
        PERMISSION,
        "pullrequest_state_check",
        "git_mergeability_check",
    ];
    for check in checks.iter().filter(|c| c["blocking"] == true) {
        let kind = check["type"].as_str().unwrap_or_default();
        if !told.contains(&kind) && !(draft && kind.contains("draft")) {
            why.push(sentence(check, kind));
        }
    }
    why
}

/// One merge check that blocks; what its own app says of it is that app's words.
fn sentence(check: &Value, kind: &str) -> String {
    let rule = check["check"]["kind"].as_str().unwrap_or(kind);
    let wants = check["requirement"][rule].as_u64();
    let has = |what: &str| check["observed"][what].as_u64().unwrap_or_default();
    match (rule, wants) {
        ("minimum_approvals", Some(wants)) => format!(
            "It needs {} and has {}.",
            counted(wants as usize, "approval"),
            has("approval_count")
        ),
        ("minimum_successful_builds", Some(wants)) => format!(
            "It needs {} to pass and has {}.",
            counted(wants as usize, "build"),
            has("successful_build_count")
        ),
        ("no_changes_requested", _) => "A reviewer asked for changes.".into(),
        ("failed_builds", _) => "A build fails.".into(),
        ("in_progress_builds", _) => "A build still runs.".into(),
        ("resolved_tasks", _) => match has("unresolved_task_count") {
            1 => "1 task is not done.".into(),
            0 => "Not every task is done.".into(),
            some => format!("{some} tasks are not done."),
        },
        _ => {
            let name = check["check"]["name"].as_str().map(str::to_owned);
            let name = name.unwrap_or_else(|| rule.trim_end_matches("_check").replace('_', " "));
            let said = check["message"]
                .as_str()
                .and_then(|m| m.trim().lines().next());
            match said.filter(|s| !s.is_empty()) {
                Some(said) => format!("{name}: {said}"),
                None => format!("Not met yet: {name}."),
            }
        }
    }
}

/// Merged once Bitbucket says so.
pub(super) fn merge(repo: &str, n: &str, strategy: &str) -> Result<(), ReadFailure> {
    let (pr, strategy, wait) = (
        format!("--pull-request={n}"),
        format!("--merge-strategy={strategy}"),
        format!("--wait-timeout={WAIT}"),
    );
    let args = ["bitbucket", "pull-requests", "merge", &pr, &strategy];
    let rest = ["--wait", &wait, "--repo", repo];
    let done = run_within(&[&args[..], &rest].concat(), WAIT + 30);
    done.unwrap_or(Err(("timeout", None))).map(|_| ())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn merge_checks_say_what_they_wait_for() {
        let standard = |kind: &str, wants: Value, has: Value, blocking: bool| {
            json!({"type": "standard_merge_check", "status": "FAILED", "blocking": blocking,
                "check": {"kind": kind}, "requirement": wants, "observed": has})
        };
        let checks = [
            json!({"type": PERMISSION, "status": "FAILED", "blocking": true}),
            standard(
                "minimum_approvals",
                json!({"minimum_approvals": 2}),
                json!({"approval_count": 1}),
                true,
            ),
            standard(
                "resolved_tasks",
                json!({}),
                json!({"unresolved_task_count": 1}),
                true,
            ),
            standard("failed_builds", json!({}), json!({}), false),
            json!({"type": "custom_pre_merge_check", "status": "FAILED", "blocking": true,
                "check": {"name": "Tide owners"}, "message": "1 more owner has to approve.\n"}),
            json!({"type": "maximum_commits_behind_check", "status": "FAILED", "blocking": true}),
        ];
        assert_eq!(
            blocked(&checks, false),
            [
                "It needs 2 approvals and has 1.",
                "1 task is not done.",
                "Tide owners: 1 more owner has to approve.",
                "Not met yet: maximum commits behind."
            ]
        );
        assert_eq!(may_merge(&checks), Some(false));
        let passed = json!({"type": PERMISSION, "status": "PASSED", "blocking": false});
        assert_eq!(may_merge(&[passed]), Some(true));
        let unknown = json!({"type": PERMISSION, "status": "UNKNOWN", "blocking": false});
        assert_eq!(may_merge(&[unknown]), None);
    }
}
