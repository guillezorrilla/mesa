//! A repository's pull requests as `gh pr list` reports them (git/pull-requests.ts
//! `listPullRequests`, `matchBranches`), read as its zod schema reads them.

use serde_json::{Value, json};

/// gh's list limit; a list this long may miss older pull requests.
const LIMIT: usize = 100;

/// `listPullRequests`: the repository's latest pull requests in `cwd`, any state, and whether
/// the list stopped at gh's limit; else why not (`failed`, `timeout` or `invalid-data`).
pub fn list(cwd: &str) -> Result<(Vec<Value>, bool), &'static str> {
    let prs = gh_pr_list(cwd, &["--limit", "100"])?;
    let limited = prs.len() == LIMIT;
    Ok((prs, limited))
}

/// `branchPullRequests`: the newest pull requests from `branch`, any state, a fork's of the
/// same name among them.
pub fn of_branch(cwd: &str, branch: &str) -> Result<Vec<Value>, &'static str> {
    gh_pr_list(cwd, &["--head", branch, "--limit", "5"])
}

/// `ghPrList`: `gh pr list --state all` in `cwd` with `extra`, read as pull requests. A gh
/// that does not start reads as `failed`, one past its 30 s as `timeout`.
fn gh_pr_list(cwd: &str, extra: &[&str]) -> Result<Vec<Value>, &'static str> {
    const FIELDS: &str = "number,title,url,state,isDraft,headRefName,headRefOid,isCrossRepository,updatedAt,mergedAt,closedAt";
    let args: Vec<String> = ["pr", "list", "--state", "all"]
        .iter()
        .chain(extra)
        .chain(&["--json", FIELDS])
        .map(|s| (*s).to_owned())
        .collect();
    if !crate::shared::programs::which::on_path("gh") {
        return Err("failed");
    }
    let ran = crate::code::programs::gh_in(cwd, &args, 30).ok_or("timeout")?;
    if !ran.ok {
        return Err("failed");
    }
    let Some(Some(raw)) = crate::shared::formats::js_json::parse(&ran.stdout) else {
        return Err("invalid-data");
    };
    raw.as_array()
        .and_then(|a| a.iter().map(pull_request).collect::<Option<Vec<_>>>())
        .ok_or("invalid-data")
}

/// `PullRequestSchema`: the fields it names, in its order (zod drops the rest).
fn pull_request(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let number = o.get("number")?;
    if number.as_f64()?.fract() != 0.0 {
        return None;
    }
    let text = |k: &str| o.get(k).filter(|v| v.is_string()).cloned();
    let url = text("url")?;
    if !crate::shared::formats::https_url::https_url(url.as_str()?) {
        return None;
    }
    let state = text("state")
        .filter(|s| ["OPEN", "CLOSED", "MERGED"].contains(&s.as_str().unwrap_or_default()))?;
    let flag = |k: &str| o.get(k).filter(|v| v.is_boolean()).cloned();
    let nullable = |k: &str| o.get(k).filter(|v| v.is_null() || v.is_string()).cloned();
    let mut read = json!({
        "number": number,
        "title": text("title")?,
        "url": url,
        "state": state,
        "isDraft": flag("isDraft")?,
        "headRefName": text("headRefName")?,
        "isCrossRepository": flag("isCrossRepository")?,
        "updatedAt": text("updatedAt")?,
        "mergedAt": nullable("mergedAt")?,
        "closedAt": nullable("closedAt")?,
    });
    if let Some(tip) = text("headRefOid") {
        read["headRefOid"] = tip;
    }
    Some(read)
}

/// Whether `pr` is from `branch` of this repository; a fork's branch of the same name is not.
pub fn is_from(pr: &Value, branch: &str) -> bool {
    pr["isCrossRepository"] != true && pr["headRefName"] == branch
}

/// `matchBranches`: each pull request from this repository whose head branch `branches` names,
/// with that branch's sessions; a fork's never matches.
pub fn match_branches<'a>(
    prs: &'a [Value],
    branches: &[(String, Vec<String>)],
) -> Vec<(&'a Value, Vec<String>)> {
    prs.iter()
        .filter_map(|pr| {
            let (_, ids) = branches.iter().find(|(b, _)| is_from(pr, b))?;
            Some((pr, ids.clone()))
        })
        .collect()
}

/// `cardState`: a pull request's state as a card colours it; an open draft is `draft`.
pub fn card_state(pr: &Value) -> &'static str {
    match pr["state"].as_str() {
        Some("OPEN") if pr["isDraft"] == true => "draft",
        Some("OPEN") => "open",
        Some("MERGED") => "merged",
        _ => "closed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forks_never_match_and_drafts_show() {
        let prs = vec![
            json!({"headRefName": "a", "isCrossRepository": true, "state": "OPEN", "isDraft": false}),
            json!({"headRefName": "a", "isCrossRepository": false, "state": "OPEN", "isDraft": true}),
        ];
        let matched = match_branches(&prs, &[("a".into(), vec!["s1".into()])]);
        assert_eq!(matched.len(), 1);
        assert_eq!(card_state(matched[0].0), "draft");
        assert!(pull_request(&json!({"number": 1.5})).is_none());
    }
}
