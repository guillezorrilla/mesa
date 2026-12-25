//! My Pending drafts on GitHub: the comments and the summary of my one pending review.

use serde_json::{Value, json};

use crate::prs::drafts::input::DraftInput;
use crate::prs::drafts::place::SUMMARY_PREFIX;
use crate::prs::drafts::refused::{not_mine, not_taken};
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::github::{at, gh_graphql, repo_vars};

const PENDING: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      id
      pending: reviews(states: PENDING, first: 1) {
        nodes { id body comments(first: 100) { nodes { id } } }
      }
    }
  }
}";

const START: &str = "mutation($pr: ID!, $body: String) {
  addPullRequestReview(input: {pullRequestId: $pr, body: $body}) { pullRequestReview { id body } }
}";

const INLINE: &str = "mutation($review: ID!, $path: String!, $line: Int!, $side: DiffSide!, $startLine: Int, $startSide: DiffSide, $body: String!) {
  addPullRequestReviewThread(input: {pullRequestReviewId: $review, path: $path, line: $line, side: $side, startLine: $startLine, startSide: $startSide, body: $body}) {
    thread { comments(first: 1) { nodes { id path line body } } }
  }
}";

const REPLY: &str = "mutation($review: ID!, $thread: ID!, $body: String!) {
  addPullRequestReviewThreadReply(input: {pullRequestReviewId: $review, pullRequestReviewThreadId: $thread, body: $body}) {
    comment { id path line body }
  }
}";

pub(crate) const SUMMARY: &str = "mutation($review: ID!, $body: String!) {
  updatePullRequestReview(input: {pullRequestReviewId: $review, body: $body}) {
    pullRequestReview { id body comments { totalCount } }
  }
}";

pub(crate) const DELETE_EMPTY: &str = "mutation($review: ID!) {
  deletePullRequestReview(input: {pullRequestReviewId: $review}) { pullRequestReview { id } }
}";

const EDIT_COMMENT: &str = "mutation($id: ID!, $body: String!) {
  updatePullRequestReviewComment(input: {pullRequestReviewCommentId: $id, body: $body}) {
    pullRequestReviewComment { id }
  }
}";

/// The comment, or the review's summary, changed in place in my pending review; its id.
pub(crate) fn edit_github(
    repo: &str,
    number: f64,
    id: &str,
    text: &str,
) -> Result<String, ReadFailure> {
    own_github(repo, number, id)?;
    let (raw, changed) = match id.strip_prefix(SUMMARY_PREFIX) {
        Some(review) => (
            gh_graphql(repo, SUMMARY, &[("review", review), ("body", text)], &[])?,
            "/data/updatePullRequestReview/pullRequestReview/id",
        ),
        None => (
            gh_graphql(repo, EDIT_COMMENT, &[("id", id), ("body", text)], &[])?,
            "/data/updatePullRequestReviewComment/pullRequestReviewComment/id",
        ),
    };
    raw.pointer(changed)
        .and_then(Value::as_str)
        .ok_or(("invalid-data", None))?;
    Ok(id.to_owned())
}

const DELETE_COMMENT: &str = "mutation($id: ID!) {
  deletePullRequestReviewComment(input: {id: $id}) { clientMutationId }
}";

/// `discardGithub`: only a draft of mine on this PR; a comment deleted, or the summary cut to what
/// is `left` of it (the review removed when nothing is in it).
pub(crate) fn discard_github(
    repo: &str,
    number: f64,
    id: &str,
    left: &str,
) -> Result<(), ReadFailure> {
    own_github(repo, number, id)?;
    let Some(review) = id.strip_prefix(SUMMARY_PREFIX) else {
        let raw = gh_graphql(repo, DELETE_COMMENT, &[("id", id)], &[])?;
        at(&raw, &["deletePullRequestReviewComment"])?
            .as_object()
            .ok_or(("invalid-data", None))?;
        return Ok(());
    };
    let raw = gh_graphql(repo, SUMMARY, &[("review", review), ("body", left)], &[])?;
    let comments = at(
        &raw,
        &[
            "updatePullRequestReview",
            "pullRequestReview",
            "comments",
            "totalCount",
        ],
    )?;
    if left.is_empty() && comments.as_f64() == Some(0.0) {
        let raw = gh_graphql(repo, DELETE_EMPTY, &[("review", review)], &[])?;
        raw.get("data")
            .and_then(|d| d.get("deletePullRequestReview"))
            .ok_or(("invalid-data", None))?;
    }
    Ok(())
}

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str, ReadFailure> {
    v.get(k)
        .and_then(Value::as_str)
        .ok_or(("invalid-data", None))
}

/// `pendingOf`: the PR's id and my pending review on it, if I have one (id, body, comment ids).
pub(crate) fn pending_of(repo: &str, number: f64) -> Result<(String, Option<Value>), ReadFailure> {
    let (owner, name) = repo_vars(repo);
    let raw = gh_graphql(
        repo,
        PENDING,
        &[("owner", owner), ("name", name)],
        &[("number", number)],
    )?;
    let pr = at(&raw, &["repository", "pullRequest"])?;
    let review = at(&raw, &["repository", "pullRequest", "pending", "nodes"])?
        .as_array()
        .ok_or(("invalid-data", None))?
        .first()
        .cloned();
    Ok((text(pr, "id")?.to_owned(), review))
}

/// Whether `id` is one of my Pending drafts on this GitHub PR: a comment, or the review summary.
pub(crate) fn own_github(repo: &str, number: f64, id: &str) -> Result<(), ReadFailure> {
    let (_, pending) = pending_of(repo, number)?;
    let review = id.strip_prefix(SUMMARY_PREFIX);
    let mine = match (&pending, review) {
        (Some(p), Some(r)) => p["id"] == r,
        (Some(p), None) => p["comments"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|c| c["id"] == id),
        (None, _) => false,
    };
    if mine {
        Ok(())
    } else {
        Err(not_mine(id, number))
    }
}

/// The pending review a refused draft started goes when nothing else is in it by now, as GitHub
/// takes no summary in one started without it. Best effort: the refusal is what is said.
fn drop_started(repo: &str, number: f64) {
    let Ok((_, Some(review))) = pending_of(repo, number) else {
        return;
    };
    let empty = review["comments"]["nodes"]
        .as_array()
        .is_some_and(Vec::is_empty)
        && review["body"].as_str() == Some("");
    if let Some(id) = review["id"].as_str().filter(|_| empty) {
        let _ = gh_graphql(repo, DELETE_EMPTY, &[("review", id)], &[]);
    }
}

/// A comment as a draft (`Comment`: id, path, line, body), on one line until its range is known.
pub(crate) fn comment(c: &Value) -> Result<Value, ReadFailure> {
    let line = match c.get("line") {
        Some(Value::Null) => Value::Null,
        Some(l) if l.as_f64().is_some_and(|n| n.fract() == 0.0) => l.clone(),
        _ => return Err(("invalid-data", None)),
    };
    Ok(
        json!({"id": text(c, "id")?, "path": text(c, "path")?, "line": line, "from": null, "side": "new", "body": text(c, "body")?}),
    )
}

/// `summaryDraft`: my pending review's body as a draft with no place.
fn summary(review: &Value) -> Result<Value, ReadFailure> {
    Ok(
        json!({"id": format!("{SUMMARY_PREFIX}{}", text(review, "id")?), "path": null, "line": null, "from": null, "side": null, "body": text(review, "body")?}),
    )
}

/// `draftGithub`: my pending review, started (with no event, so it stays pending) when I have
/// none, a summary written first starting it; then the draft in it.
pub(crate) fn draft_github(
    repo: &str,
    number: f64,
    input: &DraftInput,
) -> Result<Value, ReadFailure> {
    let inline = input.path.zip(input.line);
    let is_summary = inline.is_none() && input.reply_to.is_none();
    let (pr, mine) = pending_of(repo, number)?;
    let (review, started) = match mine {
        Some(r) => (r, false),
        None => {
            let mut vars = vec![("pr", pr.as_str())];
            if is_summary {
                vars.push(("body", input.text));
            }
            let raw = gh_graphql(repo, START, &vars, &[])?;
            (
                at(&raw, &["addPullRequestReview", "pullRequestReview"])?.clone(),
                true,
            )
        }
    };
    let id = text(&review, "id")?.to_owned();
    if let Some((path, line)) = inline {
        let made = inline_github(repo, &id, path, line, input);
        if started && made.as_ref().is_err_and(|(reason, _)| *reason == "refused") {
            drop_started(repo, number);
        }
        return made;
    }
    if let Some(to) = input.reply_to {
        let raw = gh_graphql(
            repo,
            REPLY,
            &[("review", &id), ("thread", to), ("body", input.text)],
            &[],
        )?;
        let mut c = comment(at(&raw, &["addPullRequestReviewThreadReply", "comment"])?)?;
        c["replyTo"] = json!(to);
        return Ok(c);
    }
    if started {
        return summary(&review);
    }
    let body = text(&review, "body")?;
    if crate::shared::formats::schema::js_trim(body).is_empty() {
        let why = "GitHub cannot add a summary to a pending review that has none; write it as the --text of mesa prs finish";
        return Err(("failed", Some(why.into())));
    }
    let body = format!("{body}\n\n{}", input.text);
    let raw = gh_graphql(repo, SUMMARY, &[("review", &id), ("body", &body)], &[])?;
    summary(at(&raw, &["updatePullRequestReview", "pullRequestReview"])?)
}

/// A thread begun in my pending review; GitHub answers a place it does not take with no thread.
fn inline_github(
    repo: &str,
    review: &str,
    path: &str,
    line: f64,
    input: &DraftInput,
) -> Result<Value, ReadFailure> {
    let side = if input.old { "LEFT" } else { "RIGHT" };
    let mut strings = vec![
        ("review", review),
        ("path", path),
        ("side", side),
        ("body", input.text),
    ];
    let mut ints = vec![("line", line)];
    if let Some(from) = input.from {
        strings.push(("startSide", side));
        ints.push(("startLine", from));
    }
    let raw = gh_graphql(repo, INLINE, &strings, &ints)
        .map_err(|failure| not_taken("GitHub", input, failure))?;
    let thread = at(&raw, &["addPullRequestReviewThread"])?;
    if thread["thread"].is_null() {
        return Err(not_taken("GitHub", input, ("refused", None)));
    }
    let first = thread["thread"]["comments"]["nodes"]
        .as_array()
        .and_then(|nodes| nodes.first());
    let mut d = comment(first.ok_or(("invalid-data", None))?)?;
    d["from"] = json!(input.from.map(crate::shared::formats::js_json::number));
    d["side"] = json!(input.side());
    Ok(d)
}
