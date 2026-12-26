//! `mesa prs resolve`: one review thread of a pull request resolved, or opened again, never by a
//! review session (ADR-0024), kept as a connection receipt. The phone's resolve reads it.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::reach::Reached;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::failure::{ReadFailure, unwrap};
use crate::prs::reach::github::gh_graphql;
use crate::prs::receipt::receipt;

const RESOLVE: &str = "mutation($thread: ID!) {
  resolveReviewThread(input: {threadId: $thread}) { thread { id isResolved } }
}";
const UNRESOLVE: &str = "mutation($thread: ID!) {
  unresolveReviewThread(input: {threadId: $thread}) { thread { id isResolved } }
}";
const THREAD: &str = "query($thread: ID!) {
  node(id: $thread) {
    ... on PullRequestReviewThread { pullRequest { number repository { nameWithOwner } } }
  }
}";

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(resolved(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn resolved(call: &Call) -> Result<ExitCode, Failure> {
    crate::prs::reach::guard::not_in_a_review(call, "resolve a thread")?;
    let (project, thread) = (call.arg("project"), call.arg("thread"));
    let number = crate::prs::reach::number(call.arg("number"));
    let resolved = !call.values.given("reopen");
    let at = crate::prs::reach::reached(call, project)?;
    let _acting = crate::prs::list::kept::acting(call, &at, number);
    let n = crate::shared::formats::js_json::number_text(number);
    // The receipt names this pull request, so a thread on any other is refused before a write.
    let there = match at.provider {
        "github" => on_github(&at, thread, number),
        _ => on_bitbucket(&at.repo, thread, &n),
    };
    if !unwrap(at.cli(), there)? {
        return Err(Failure::new(
            "not_found",
            format!("{thread} is not a review thread on {project} #{n}"),
        ));
    }
    let done = match at.provider {
        "github" => set_github(&at.repo, thread, resolved),
        _ => set_bitbucket(&at.repo, thread, &n, resolved),
    };
    let done = unwrap(at.cli(), done)?;
    let word = if resolved { "Resolved" } else { "Reopened" };
    let mut action = receipt(
        project,
        number,
        format!("{word} a thread on {project} #{n}"),
        json!({"thread": thread, "resolved": resolved}),
        json!({"provider": at.provider}),
    );
    action.actor = crate::profile::context::window_id();
    let text = format!("{word} {thread}");
    Ok(crate::receipts::write::recorded(
        call.json,
        done,
        &text,
        crate::receipts::write::record_or_warn(call, action),
    ))
}

/// Whether `thread` is one of pull request `number`.
fn on_github(at: &Reached, thread: &str, number: f64) -> Result<bool, ReadFailure> {
    let raw = gh_graphql(&at.repo, THREAD, &[("thread", thread)], &[])?;
    let node = raw.get("data").and_then(|d| d.get("node"));
    let pr = &node.ok_or(("invalid-data", None))?["pullRequest"];
    let repo = pr["repository"]["nameWithOwner"].as_str();
    Ok(repo.is_some_and(|r| r.eq_ignore_ascii_case(&at.repo))
        && pr["number"].as_f64() == Some(number))
}

fn set_github(repo: &str, thread: &str, resolved: bool) -> Result<Value, ReadFailure> {
    let (query, key) = if resolved {
        (RESOLVE, "resolveReviewThread")
    } else {
        (UNRESOLVE, "unresolveReviewThread")
    };
    let raw = gh_graphql(repo, query, &[("thread", thread)], &[])?;
    let thread = &raw["data"][key]["thread"];
    match (thread["id"].as_str(), thread["isResolved"].as_bool()) {
        (Some(id), Some(resolved)) => Ok(json!({"thread": id, "resolved": resolved})),
        _ => Err(("invalid-data", None)),
    }
}

/// Whether comment `thread` begins a thread on a line of pull request `n`, which others see: a thread
/// there is named by its first comment.
fn on_bitbucket(repo: &str, thread: &str, n: &str) -> Result<bool, ReadFailure> {
    if thread.is_empty() || !thread.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(false);
    }
    let (comment, repo) = (format!("--comment={thread}"), format!("--repo={repo}"));
    let args = ["bitbucket", "pull-requests", "comment", "get", n];
    match twg(&[&args[..], &[&comment, &repo]].concat()) {
        // One deleted still names the thread its answers are in.
        Ok(found) => Ok(found["parent"]["id"].is_null()
            && found["inline"].is_object()
            && found["pending"] != true),
        Err(("failed", Some(why))) if why.to_lowercase().contains("not found") => Ok(false),
        Err(failure) => Err(failure),
    }
}

fn set_bitbucket(repo: &str, thread: &str, n: &str, resolved: bool) -> Result<Value, ReadFailure> {
    let (pr, comment) = (format!("--pull-request={n}"), format!("--comment={thread}"));
    let repo = format!("--repo={repo}");
    let verb = if resolved { "resolve" } else { "reopen" };
    let args = ["bitbucket", "pull-requests", "comment", verb];
    let done = twg(&[&args[..], &[&pr, &comment, &repo]].concat())?;
    let now = if resolved { "resolved" } else { "reopened" };
    match done["status"] == now {
        true => Ok(json!({"thread": thread, "resolved": resolved})),
        false => Err(("invalid-data", None)),
    }
}
