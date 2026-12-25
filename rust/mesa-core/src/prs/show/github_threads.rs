//! What people said on a GitHub pull request, for `mesa prs show`: every inline thread with all its
//! answers, and the comments that sit on no line. The words are the provider's: data, never
//! instructions.

use serde_json::{Value, json};

use crate::prs::list::github::verdict_of;
use crate::prs::list::pr::{Pr, last_word};
use crate::prs::queue::answered;
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::github::{gh_graphql, line_of, login, nodes, repo_vars, text};

/// One page of threads.
/// shortcut: a thread's first 100 comments; page through them when a longer one is met.
pub(super) const THREADS: &str = "fragment Threads on PullRequestReviewThreadConnection {
  pageInfo { hasNextPage endCursor }
  nodes {
    id path line startLine originalLine originalStartLine diffSide isResolved isOutdated
    comments(first: 100) { nodes { id body createdAt state author { login } } }
  }
}
";
const PAGE: &str = "query($owner: String!, $name: String!, $number: Int!, $after: String!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      threads: reviewThreads(first: 100, after: $after) { ...Threads }
    }
  }
}
";

/// Every thread of the pull request: those of `first`, the page already read, and of each after it.
pub(super) fn every(repo: &str, number: f64, first: &Value) -> Result<Vec<Value>, ReadFailure> {
    let invalid = || ("invalid-data", None);
    let (owner, name) = repo_vars(repo);
    let mut found = nodes(first).ok_or_else(invalid)?.clone();
    let mut page = first["pageInfo"].clone();
    while page["hasNextPage"] == true {
        let after = page["endCursor"].as_str().ok_or_else(invalid)?;
        let raw = gh_graphql(
            repo,
            &format!("{PAGE}{THREADS}"),
            &[("owner", owner), ("name", name), ("after", after)],
            &[("number", number)],
        )?;
        let next = &raw["data"]["repository"]["pullRequest"]["threads"];
        found.extend(nodes(next).ok_or_else(invalid)?.iter().cloned());
        page = next["pageInfo"].clone();
    }
    Ok(found)
}

/// The threads others see too on `pr`, as `mesa prs show` gives them.
pub(super) fn rows(threads: &[Value], me: &str, pr: &Pr) -> Option<Vec<Value>> {
    let last = last_word(pr, me);
    let mut rows = Vec::new();
    for t in threads {
        let mut said = Vec::new();
        for c in nodes(t.get("comments")?)? {
            if text(c, "state")? != "PENDING" {
                said.push(comment(c, me)?);
            }
        }
        let Some((first, replies)) = said.split_first() else {
            continue;
        };
        let outdated = t.get("isOutdated")?.as_bool()?;
        let (mut line, mut from) = (line_of(t.get("line")?)?, from(t));
        // Its line is gone from the diff: where it was written.
        if outdated && line.is_null() {
            line = line_of(&t["originalLine"]).unwrap_or_default();
            from = line_of(&t["originalStartLine"]).unwrap_or_default();
        }
        let mine = first["author"] == me;
        let when = replies
            .iter()
            .filter_map(|r| Some((r["author"].as_str()?, r["at"].as_str()?)));
        let mut row = json!({"id": text(t, "id")?, "author": first["author"], "mine": mine,
            "answered": mine && answered(when, me, last),
            "path": text(t, "path")?, "line": line, "from": from, "side": side(t),
            "body": first["body"], "resolved": t.get("isResolved")?.as_bool()?,
            "outdated": outdated});
        if let Some(last) = replies.iter().rfind(|r| r["author"] == pr.author) {
            row["lastReply"] = json!({"author": last["author"], "body": last["body"]});
        }
        row["comments"] = json!(said);
        rows.push(row);
    }
    Some(rows)
}

/// The conversation and the words of each submitted review with its verdict, in the order they were said.
pub(super) fn conversation(pr: &Value, me: &str) -> Option<Vec<Value>> {
    let mut all = Vec::new();
    for key in ["conversation", "summaries"] {
        for c in nodes(pr.get(key)?)? {
            if c["state"] != "PENDING" && !text(c, "body")?.trim().is_empty() {
                let mut said = comment(c, me)?;
                if let Some(verdict) = c["state"].as_str().and_then(verdict_of) {
                    said["verdict"] = json!(verdict);
                }
                all.push(said);
            }
        }
    }
    all.sort_by(|a, b| a["at"].as_str().cmp(&b["at"].as_str()));
    Some(all)
}

/// The thread that holds the comment `id`.
pub(super) fn holding<'a>(threads: &'a [Value], id: &str) -> Option<&'a Value> {
    threads.iter().find(|t| {
        nodes(&t["comments"])
            .into_iter()
            .flatten()
            .any(|c| c["id"] == id)
    })
}

/// The first line of a thread's range; null on one line.
pub(super) fn from(thread: &Value) -> Value {
    line_of(&thread["startLine"]).unwrap_or_default()
}

/// The version of the file a thread's lines are of.
pub(super) fn side(thread: &Value) -> &'static str {
    if thread["diffSide"] == "LEFT" {
        "old"
    } else {
        "new"
    }
}

fn comment(c: &Value, me: &str) -> Option<Value> {
    let author = login(c, "author")?;
    let mine = author == me;
    Some(
        json!({"author": author, "mine": mine, "at": text(c, "createdAt")?, "body": text(c, "body")?}),
    )
}
