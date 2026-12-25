//! One GitHub pull request read in full for `mesa prs show` (github-show.ts `showGithub`), with one
//! `gh api graphql` call, and one more for each hundred threads past the first.

use serde_json::{Map, Value, json};

use super::PrRead;
use super::github_threads::{self, THREADS};
use crate::prs::changes::since::reviewed;
use crate::prs::checks::row::{github_check, github_rollup, order_checks};
use crate::prs::drafts::place::SUMMARY_PREFIX;
use crate::prs::list::github::PR_FACTS;
use crate::prs::merge::github::{MERGE_FACTS, rules};
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::github::{gh_graphql, repo_vars};
use crate::prs::reach::github::{line_of, nodes, text};

/// github-show.ts's QUERY, PR_FACTS, THREADS and MERGE_FACTS appended.
/// shortcut: the last 100 conversation comments and reviews; page through them when more are missed.
const QUERY: &str = "query($owner: String!, $name: String!, $number: Int!) {
  viewer { login }
  repository(owner: $owner, name: $name) {
    ...MergeRules
    pullRequest(number: $number) {
      ...PrFacts ...MergeGate
      mergeable body baseRefName headRefOid baseRefOid additions deletions
      autoMergeRequest { mergeMethod }
      files(first: 100) { nodes { path additions deletions } }
      head: commits(last: 1) { nodes { commit { statusCheckRollup { state contexts(first: 50) { nodes {
  __typename
  ... on CheckRun { name status conclusion detailsUrl }
  ... on StatusContext { context state targetUrl }
} } } } } }
      threads: reviewThreads(first: 100) { ...Threads }
      conversation: comments(last: 100) { nodes { body createdAt author { login } } }
      summaries: reviews(last: 100) { nodes {
        body createdAt state author { login }
        commit { oid } comments(first: 20) { nodes { replyTo { id } } }
      } }
      pending: reviews(states: PENDING, first: 1) {
        nodes { id body comments(first: 100) { nodes { id path line body replyTo { id } } } }
      }
    }
  }
}
";

/// `showGithub`: one GitHub PR in full.
pub(super) fn show_github(repo: &str, number: f64) -> Result<PrRead, ReadFailure> {
    let query = format!("{QUERY}{THREADS}{MERGE_FACTS}{PR_FACTS}");
    let (owner, name) = repo_vars(repo);
    let raw = gh_graphql(
        repo,
        &query,
        &[("owner", owner), ("name", name)],
        &[("number", number)],
    )?;
    let first = &raw["data"]["repository"]["pullRequest"]["threads"];
    let threads = github_threads::every(repo, number, first)?;
    github_read(&raw, &threads).ok_or(("invalid-data", None))
}

fn github_read(raw: &Value, threads: &[Value]) -> Option<PrRead> {
    let data = raw.get("data")?;
    let me = text(data.get("viewer")?, "login")?;
    let repository = data.get("repository")?;
    let node = repository.get("pullRequest")?;
    let mut pr = crate::prs::list::github::to_pr(node, &me)?;
    let rules = rules(repository, node);
    pr.facts.may_merge = rules.may;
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
    let checks = github_rollup(rollup.and_then(|r| r["state"].as_str()));
    let mut check_list = Vec::new();
    if let Some(r) = rollup {
        for c in nodes(r.get("contexts")?)? {
            check_list.push(github_check(c)?);
        }
    }
    let mut drafts = Vec::new();
    if let Some(review) = nodes(node.get("pending")?)?.first() {
        let id = text(review, "id")?;
        let body = text(review, "body")?;
        if !crate::shared::formats::schema::js_trim(&body).is_empty() {
            drafts.push(
                json!({"id": format!("{SUMMARY_PREFIX}{id}"), "path": null, "line": null,
                "from": null, "side": null, "body": body}),
            );
        }
        for c in nodes(review.get("comments")?)? {
            let cid = text(c, "id")?;
            let own = github_threads::holding(threads, &cid);
            let mut d = json!({"id": cid, "path": text(c, "path")?, "line": line_of(c.get("line")?)?,
                "from": own.map_or(Value::Null, github_threads::from),
                "side": own.map_or("new", github_threads::side), "body": text(c, "body")?});
            // A reply names the comment it answers; the detail names threads.
            match c.get("replyTo")? {
                Value::Null => {}
                r => {
                    let to = text(r, "id")?;
                    let thread = own.or_else(|| github_threads::holding(threads, &to));
                    d["replyTo"] = json!(thread.map_or(Some(to), |t| text(t, "id"))?);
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
    if let Some(sha) = node.get("baseRefOid").and_then(Value::as_str) {
        detail.insert("baseSha".into(), json!(sha));
    }
    detail.insert("additions".into(), int("additions")?);
    detail.insert("deletions".into(), int("deletions")?);
    detail.insert("checks".into(), checks);
    detail.insert("checkList".into(), json!(order_checks(check_list)));
    detail.insert("autoMerge".into(), auto);
    detail.insert(
        "merge".into(),
        if pr.state == "open" {
            rules.json()
        } else {
            Value::Null
        },
    );
    detail.insert(
        "conversation".into(),
        json!(github_threads::conversation(node, &me)?),
    );
    detail.insert("drafts".into(), json!(drafts));
    detail.insert("files".into(), json!(files));
    let threads = github_threads::rows(threads, &me, &pr)?;
    let reviewed = reviewed::on_github(nodes(node.get("summaries")?)?, &me);
    Some(PrRead {
        reviewed,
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
        let pending = json!({"nodes": [{"id": "R1", "body": " ", "comments": {"nodes": [
                {"id": "C3", "path": "a.ts", "line": 4, "body": "and", "replyTo": {"id": "C1"}}]}}]});
        let threads = json!({"pageInfo": {"hasNextPage": false}, "nodes": [{"id": "T1", "path": "a.ts", "line": 4,
                "startLine": 2, "diffSide": "LEFT", "isResolved": false, "isOutdated": false,
                "comments": {"nodes": [
                    {"id": "C1", "body": "why?", "author": {"login": "me"}, "createdAt": "2026-01-01T00:00:00Z", "state": "SUBMITTED"},
                    {"id": "C2", "body": "because", "author": {"login": "ann"}, "createdAt": "2026-01-02T00:00:00Z", "state": "SUBMITTED"},
                    {"id": "C3", "body": "and", "author": {"login": "me"}, "createdAt": "2026-01-02T00:00:00Z", "state": "PENDING"}]}}]});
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
            "reviewThreads": {"nodes": []}, "conversation": {"nodes": []}, "summaries": {"nodes": []},
            "threads": threads,
            "pending": pending
        }}}})
    }

    #[test]
    fn a_github_pr_reads_its_threads_drafts_and_checks() {
        let raw = github_node();
        let threads = nodes(&raw["data"]["repository"]["pullRequest"]["threads"]).unwrap();
        let read = github_read(&raw, threads).unwrap();
        assert_eq!(read.threads[0]["comments"].as_array().unwrap().len(), 2);
        assert_eq!(
            read.threads[0]["lastReply"],
            json!({"author": "ann", "body": "because"})
        );
        assert_eq!(
            read.detail["drafts"],
            json!([{"id": "C3", "path": "a.ts", "line": 4, "from": 2, "side": "old", "body": "and", "replyTo": "T1"}])
        );
        assert_eq!(read.detail["checks"], "failing");
        assert_eq!(
            read.detail["checkList"][0],
            json!({"name": "test", "state": "failing", "url": "https://ci/1"})
        );
        assert_eq!(read.detail["headRef"], "pull/7/head");
    }
}
