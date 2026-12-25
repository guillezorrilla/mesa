//! A GitHub pull request for `mesa prs checks`, read with one `gh api graphql` call.

use serde_json::{Value, json};

use super::row::github_check;
use super::{Found, Which, seconds};
use crate::bots::asks::mark::is_marked;
use crate::git::pull_requests::is_from;
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::github::{gh_graphql, repo_vars};
use crate::prs::reach::github::{line_of, login, nodes, text};
use crate::shared::formats::https_url::https_url;

const BY_BRANCH: &str = "query($owner: String!, $name: String!, $branch: String!) {
  repository(owner: $owner, name: $name) {
    pullRequests(headRefName: $branch, first: 5, orderBy: {field: CREATED_AT, direction: DESC}) {
      nodes { ...Checked }
    }
  }
}
";
const BY_NUMBER: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) { ...Checked } }
}
";
/// shortcut: the head's first 100 checks, 100 threads of 50 comments, and the last 50 comments and
/// reviews; page through them when a pull request with more is missed.
const CHECKED: &str = "fragment Checked on PullRequest {
  number title url state isDraft headRefName baseRefName isCrossRepository
  head: commits(last: 1) { nodes { commit { statusCheckRollup { contexts(first: 100) { nodes {
    __typename
    ... on CheckRun {
      databaseId name status conclusion detailsUrl startedAt completedAt
      checkSuite { workflowRun { databaseId } }
    }
    ... on StatusContext { context state targetUrl }
  } } } } } }
  reviewThreads(first: 100) { nodes {
    id isResolved path line
    comments(first: 50) { nodes { body createdAt url state author { __typename login } } }
  } }
  comments(last: 50) { nodes { id body createdAt url author { __typename login } } }
  reviews(last: 50) { nodes { id body createdAt url state author { __typename login } } }
}
";

pub(super) fn read(repo: &str, which: &Which) -> Result<Option<Found>, ReadFailure> {
    let (owner, name) = repo_vars(repo);
    let mut strings = vec![("owner", owner), ("name", name)];
    let raw = match which {
        Which::Branch(branch) => {
            strings.push(("branch", branch));
            gh_graphql(repo, &format!("{BY_BRANCH}{CHECKED}"), &strings, &[])
        }
        Which::Number(number) => gh_graphql(
            repo,
            &format!("{BY_NUMBER}{CHECKED}"),
            &strings,
            &[("number", *number)],
        ),
    }?;
    let invalid = || ("invalid-data", None);
    let repository = &raw["data"]["repository"];
    let pr = match which {
        Which::Number(_) => &repository["pullRequest"],
        Which::Branch(branch) => {
            // A fork's branch of the same name is not this one.
            let own: Vec<&Value> = nodes(&repository["pullRequests"])
                .ok_or_else(invalid)?
                .iter()
                .filter(|pr| is_from(pr, branch))
                .collect();
            let open = own.iter().find(|pr| pr["state"] == "OPEN");
            match open.or(own.first()).copied() {
                Some(pr) => pr,
                None => return Ok(None),
            }
        }
    };
    found(pr).map(Some).ok_or_else(invalid)
}

fn found(pr: &Value) -> Option<Found> {
    let url = text(pr, "url").filter(|u| https_url(u))?;
    let mut checks = Vec::new();
    if let Some(head) = nodes(pr.get("head")?)?.first() {
        for c in nodes(&head["commit"]["statusCheckRollup"]["contexts"])
            .into_iter()
            .flatten()
        {
            checks.push(checked(c)?);
        }
    }
    let mut comments = Vec::new();
    for thread in nodes(pr.get("reviewThreads")?)? {
        let said: Vec<&Value> = posted(nodes(thread.get("comments")?)?).collect();
        let Some((first, replies)) = said.split_first() else {
            continue;
        };
        let mut row = comment(first)?;
        row["id"] = json!(text(thread, "id")?);
        row["path"] = json!(text(thread, "path")?);
        row["line"] = line_of(thread.get("line")?)?;
        row["resolved"] = json!(thread.get("isResolved")?.as_bool()?);
        let replies = replies.iter().map(|r| {
            let r = comment(r)?;
            Some(json!({"author": r["author"], "bot": r["bot"], "body": r["body"]}))
        });
        row["replies"] = json!(replies.collect::<Option<Vec<_>>>()?);
        comments.push(row);
    }
    for key in ["reviews", "comments"] {
        for c in posted(nodes(pr.get(key)?)?) {
            let mut row = comment(c)?;
            row["id"] = json!(text(c, "id")?);
            comments.push(row);
        }
    }
    Some(Found {
        pr: json!({"number": pr.get("number")?.as_i64()?, "title": text(pr, "title")?, "url": url,
            "state": crate::git::pull_requests::card_state(pr),
            "branch": text(pr, "headRefName")?, "base": text(pr, "baseRefName")?}),
        checks,
        comments,
    })
}

/// A check with how long it ran, and the job whose log `gh run view` reads: a finished one of
/// GitHub Actions. Another app's check has only its link.
fn checked(c: &Value) -> Option<Value> {
    let mut check = github_check(c)?;
    let ran = seconds(&c["startedAt"], &c["completedAt"]);
    if !ran.is_null() {
        check["seconds"] = ran;
    }
    if c["status"] == "COMPLETED"
        && check["state"] != "skipped"
        && c["checkSuite"]["workflowRun"].is_object()
        && let Some(job) = c["databaseId"].as_i64()
    {
        check["log"] = json!(job.to_string());
    }
    Some(check)
}

/// The comments others see that say something: a pending one is only its writer's, and a review may
/// have no words of its own.
fn posted(comments: &[Value]) -> impl Iterator<Item = &Value> {
    comments.iter().filter(|c| {
        let said = c["body"].as_str().unwrap_or_default();
        c["state"] != "PENDING" && !said.trim().is_empty()
    })
}

/// A comment on the whole pull request, which GitHub has no way to resolve.
fn comment(c: &Value) -> Option<Value> {
    let body = text(c, "body")?;
    let bot = c["author"]["__typename"] == "Bot" || is_marked(&body);
    let mut row = json!({"id": null, "author": login(c, "author")?, "bot": bot, "path": null, "line": null,
        "body": body, "at": text(c, "createdAt")?, "resolved": false, "replies": []});
    if let Some(url) = text(c, "url").filter(|u| https_url(u)) {
        row["url"] = json!(url);
    }
    Some(row)
}
