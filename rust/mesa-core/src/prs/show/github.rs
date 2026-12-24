//! One GitHub pull request read in full for `mesa prs show` (github-show.ts `showGithub`), with one
//! `gh api graphql` call.

use serde_json::{Map, Value, json};

use super::{PrRead, SUMMARY_PREFIX};
use crate::prs::checks::row::{github_check, order_checks};
use crate::prs::list::{Failure as ReadFailure, line_of, login, nodes, text};
use crate::prs::reach::{gh_graphql, repo_vars};

/// github-show.ts's QUERY, PR_FACTS appended as core sends it.
const QUERY: &str = "query($owner: String!, $name: String!, $number: Int!) {
  viewer { login }
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      ...PrFacts
      body baseRefName headRefOid additions deletions
      autoMergeRequest { mergeMethod }
      files(first: 100) { nodes { path additions deletions } }
      head: commits(last: 1) { nodes { commit { statusCheckRollup { state contexts(first: 50) { nodes {
  __typename
  ... on CheckRun { name status conclusion detailsUrl }
  ... on StatusContext { context state targetUrl }
} } } } } }
      reviewThreads(first: 100) {
        nodes { id path line comments(last: 50) { nodes { id body } } }
      }
      pending: reviews(states: PENDING, first: 1) {
        nodes { id body comments(first: 100) { nodes { id path line body replyTo { id } } } }
      }
    }
  }
}
";

/// `showGithub`: one GitHub PR in full through one `gh api graphql` call.
pub(super) fn show_github(repo: &str, number: f64) -> Result<PrRead, ReadFailure> {
    let facts = &crate::prs::list::QUERY[crate::prs::list::QUERY
        .find("fragment PrFacts")
        .unwrap_or(0)..];
    let query = format!("{QUERY}{facts}");
    let (owner, name) = repo_vars(repo);
    let raw = gh_graphql(
        repo,
        &query,
        &[("owner", owner), ("name", name)],
        &[("number", number)],
    )?;
    github_read(&raw).ok_or(("invalid-data", None))
}

fn github_read(raw: &Value) -> Option<PrRead> {
    let data = raw.get("data")?;
    let me = text(data.get("viewer")?, "login")?;
    let node = data.get("repository")?.get("pullRequest")?;
    let pr = crate::prs::list::to_pr(node, &me)?;
    let int = |k: &str| {
        node.get(k)
            .filter(|v| v.as_f64().is_some_and(|n| n.fract() == 0.0))
            .cloned()
    };
    let auto = match node.get("autoMergeRequest")? {
        Value::Null => Value::Null,
        a => match a.get("mergeMethod")?.as_str()? {
            m @ ("MERGE" | "SQUASH" | "REBASE") => json!(m.to_lowercase()),
            _ => return None,
        },
    };
    let files = match node.get("files")? {
        Value::Null => Vec::new(),
        f => nodes(f)?
            .iter()
            .map(|f| Some(json!({"path": text(f, "path")?, "additions": f.get("additions")?.as_i64()?, "deletions": f.get("deletions")?.as_i64()?})))
            .collect::<Option<Vec<_>>>()?,
    };
    let rollup = match nodes(node.get("head")?)?.first() {
        Some(n) => match n.get("commit")?.get("statusCheckRollup")? {
            Value::Null => None,
            r => Some(r),
        },
        None => None,
    };
    let checks = match rollup.and_then(|r| r["state"].as_str()) {
        Some("SUCCESS") => json!("passing"),
        Some("FAILURE" | "ERROR") => json!("failing"),
        Some("PENDING" | "EXPECTED") => json!("pending"),
        _ => Value::Null,
    };
    let mut check_list = Vec::new();
    if let Some(r) = rollup {
        for c in nodes(r.get("contexts")?)? {
            check_list.push(github_check(c)?);
        }
    }
    // A reply names the comment it answers; the detail names threads.
    let mut thread_of: Vec<(String, String)> = Vec::new();
    let mut threads = Vec::new();
    for t in nodes(node.get("reviewThreads")?)? {
        let id = text(t, "id")?;
        let path = text(t, "path")?;
        let line = line_of(t.get("line")?)?;
        let resolved = t.get("isResolved")?.as_bool()?;
        let comments = nodes(t.get("comments")?)?;
        let mut said = Vec::new();
        for c in comments {
            thread_of.push((text(c, "id")?, id.clone()));
            if text(c, "state")? != "PENDING" {
                said.push((login(c, "author")?, text(c, "body")?));
            }
        }
        let Some((first, replies)) = said.split_first() else {
            continue;
        };
        let mut row = json!({"id": id, "author": first.0, "path": path, "line": line,
            "body": first.1, "resolved": resolved});
        if let Some(last) = replies.iter().rfind(|r| r.0 == pr.author) {
            row["lastReply"] = json!({"author": last.0, "body": last.1});
        }
        threads.push(row);
    }
    let mut drafts = Vec::new();
    if let Some(review) = nodes(node.get("pending")?)?.first() {
        let id = text(review, "id")?;
        let body = text(review, "body")?;
        if !crate::shared::formats::schema::js_trim(&body).is_empty() {
            drafts.push(json!({"id": format!("{SUMMARY_PREFIX}{id}"), "path": null, "line": null, "body": body}));
        }
        for c in nodes(review.get("comments")?)? {
            let cid = text(c, "id")?;
            let mut d = json!({"id": cid, "path": text(c, "path")?, "line": line_of(c.get("line")?)?,
                "body": text(c, "body")?});
            match c.get("replyTo")? {
                Value::Null => {}
                r => {
                    let to = text(r, "id")?;
                    let found = |k: &str| {
                        thread_of
                            .iter()
                            .find(|(c, _)| c == k)
                            .map(|(_, t)| t.clone())
                    };
                    d["replyTo"] = json!(found(&cid).or_else(|| found(&to)).unwrap_or(to));
                }
            }
            drafts.push(d);
        }
    }
    let mut detail = Map::new();
    detail.insert("body".into(), json!(text(node, "body")?));
    detail.insert("base".into(), json!(text(node, "baseRefName")?));
    detail.insert("headRef".into(), json!(format!("pull/{}/head", pr.number)));
    if let Some(sha) = node.get("headRefOid").and_then(Value::as_str) {
        detail.insert("headSha".into(), json!(sha));
    }
    detail.insert("additions".into(), int("additions")?);
    detail.insert("deletions".into(), int("deletions")?);
    detail.insert("checks".into(), checks);
    detail.insert("checkList".into(), json!(order_checks(check_list)));
    detail.insert("autoMerge".into(), auto);
    detail.insert("drafts".into(), json!(drafts));
    detail.insert("files".into(), json!(files));
    Some(PrRead {
        me,
        pr,
        detail,
        threads,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn github_node() -> Value {
        json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequest": {
            "number": 7, "title": "Tides", "url": "https://github.com/a/b/pull/7", "headRefName": "tides",
            "updatedAt": "2026-01-03T00:00:00Z", "state": "OPEN", "author": {"login": "ann"},
            "reviewRequests": {"nodes": [{"requestedReviewer": {"login": "me"}}]},
            "reviews": {"nodes": []}, "comments": {"nodes": []}, "commits": {"nodes": []},
            "body": "b", "baseRefName": "main", "additions": 3, "deletions": 1,
            "autoMergeRequest": null, "files": {"nodes": [{"path": "a.ts", "additions": 3, "deletions": 1}]},
            "head": {"nodes": [{"commit": {"statusCheckRollup": {"state": "FAILURE", "contexts": {"nodes": [
                {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://ci/1"},
                {"__typename": "StatusContext", "context": "lint", "state": "SUCCESS", "targetUrl": null}]}}}}]},
            "reviewThreads": {"nodes": [{"id": "T1", "path": "a.ts", "line": 4, "isResolved": false,
                "comments": {"nodes": [
                    {"id": "C1", "body": "why?", "author": {"login": "me"}, "createdAt": "2026-01-01T00:00:00Z", "state": "SUBMITTED"},
                    {"id": "C2", "body": "because", "author": {"login": "ann"}, "createdAt": "2026-01-02T00:00:00Z", "state": "SUBMITTED"}]}}]},
            "pending": {"nodes": [{"id": "R1", "body": " ", "comments": {"nodes": [
                {"id": "C3", "path": "a.ts", "line": 4, "body": "and", "replyTo": {"id": "C1"}}]}}]}
        }}}})
    }

    #[test]
    fn a_github_pr_reads_its_threads_drafts_and_checks() {
        let read = github_read(&github_node()).unwrap();
        assert_eq!(
            read.threads[0]["lastReply"],
            json!({"author": "ann", "body": "because"})
        );
        assert_eq!(
            read.detail["drafts"],
            json!([{"id": "C3", "path": "a.ts", "line": 4, "body": "and", "replyTo": "T1"}])
        );
        assert_eq!(read.detail["checks"], "failing");
        assert_eq!(
            read.detail["checkList"][0],
            json!({"name": "test", "state": "failing", "url": "https://ci/1"})
        );
        assert_eq!(read.detail["headRef"], "pull/7/head");
    }
}
