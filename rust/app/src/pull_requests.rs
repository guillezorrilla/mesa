//! A repository's pull requests as `gh pr list` reports them (git/pull-requests.ts
//! `listPullRequests`, `matchBranches`), read as its zod schema reads them.

use serde_json::{Value, json};

/// gh's list limit; a list this long may miss older pull requests.
const LIMIT: usize = 100;

/// `listPullRequests`: the repository's latest pull requests in `cwd`, any state, and whether
/// the list stopped at gh's limit; else why not (`failed` or `invalid-data`). shortcut: a gh
/// that runs past its 30 s (core's `timeout`) or prints no UTF-8 is `None`, for the original.
pub fn list(cwd: &str) -> Option<Result<(Vec<Value>, bool), &'static str>> {
    let args: Vec<String> = [
        "pr",
        "list",
        "--state",
        "all",
        "--limit",
        "100",
        "--json",
        "number,title,url,state,isDraft,headRefName,isCrossRepository,updatedAt,mergedAt,closedAt",
    ]
    .map(str::to_owned)
    .to_vec();
    let ran = crate::process::run_in("gh", &args, 30, cwd, &[])?;
    if !ran.ok {
        return Some(Err("failed"));
    }
    let Some(Some(raw)) = crate::js_json::parse(&ran.stdout) else {
        return Some(Err("invalid-data"));
    };
    let Some(prs) = raw
        .as_array()
        .and_then(|a| a.iter().map(pull_request).collect::<Option<Vec<_>>>())
    else {
        return Some(Err("invalid-data"));
    };
    let limited = prs.len() == LIMIT;
    Some(Ok((prs, limited)))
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
    if !crate::pr_list::https_url(url.as_str()?) {
        return None;
    }
    let state = text("state")
        .filter(|s| ["OPEN", "CLOSED", "MERGED"].contains(&s.as_str().unwrap_or_default()))?;
    let flag = |k: &str| o.get(k).filter(|v| v.is_boolean()).cloned();
    let nullable = |k: &str| o.get(k).filter(|v| v.is_null() || v.is_string()).cloned();
    Some(json!({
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
    }))
}

/// `matchBranches`: each pull request from this repository whose head branch `branches` names,
/// with that branch's sessions; a fork's never matches.
pub fn match_branches<'a>(
    prs: &'a [Value],
    branches: &[(String, Vec<String>)],
) -> Vec<(&'a Value, Vec<String>)> {
    prs.iter()
        .filter(|pr| pr["isCrossRepository"] != true)
        .filter_map(|pr| {
            let (_, ids) = branches
                .iter()
                .find(|(b, _)| pr["headRefName"] == b.as_str())?;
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
