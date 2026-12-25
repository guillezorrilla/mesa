//! `mesa prs publish` (prs/review.ts `publish`): from a live review session of the pull request, my
//! pending drafts posted as comments, never an approval (ADR-0024), with a connection receipt.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::drafts::post::publish_bitbucket;
use crate::prs::reach::failure::{ReadFailure, unwrap};
use crate::prs::reach::github::gh_graphql;
use crate::prs::receipt::receipt;
use crate::prs::review::caller::{review_caller, target};

/// github-publish.ts SUBMIT: the event a literal, so it can only ever comment.
const SUBMIT: &str = "mutation($review: ID!) {
  submitPullRequestReview(input: {pullRequestReviewId: $review, event: COMMENT}) {
    pullRequestReview { id }
  }
}";

pub fn publish(call: &Call) -> Option<ExitCode> {
    Some(published(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn published(call: &Call) -> Result<ExitCode, Failure> {
    let (project, number) = target(call)?;
    let n = crate::shared::formats::js_json::number_text(number);
    let caller = review_caller(
        call,
        &project,
        number,
        Some("post"),
        &format!(
            "publishing #{n} needs a live review session of it in {project} started to post its comments; submit drafts on the provider instead"
        ),
    )?;
    let review = &caller["review"];
    let at = crate::prs::reach::reached(call, &project)?;
    let _acting = crate::prs::list::kept::acting(call, &at, number);
    let read = if at.provider == "github" {
        publish_github(&at.repo, number)
    } else {
        crate::prs::drafts::bitbucket::drafts_bitbucket(&at.repo, number)
            .and_then(|drafts| publish_bitbucket(&at.repo, number, drafts))
            .map(|posted| posted.len() as f64)
    };
    let count = unwrap(at.cli(), read)?;
    let action = receipt(
        &project,
        number,
        format!("Published {count} review comments on {project} #{n}"),
        json!({"round": review["round"]}),
        json!({"provider": at.provider, "published": count}),
    );
    let kept = crate::receipts::write::record(call, action)
        .ok_or_else(|| Failure::internal("the receipt could not be written"))?;
    Ok(crate::receipts::write::recorded(
        call.json,
        json!({"published": count}),
        &format!("Published {count} comments on #{n}"),
        kept,
    ))
}

/// `publishGithub`: my pending review, its summary and comments, submitted as one COMMENT review.
fn publish_github(repo: &str, number: f64) -> Result<f64, ReadFailure> {
    let (_, pending) = crate::prs::drafts::github::pending_of(repo, number)?;
    let Some(pending) = pending else {
        return Ok(0.0);
    };
    let id = pending["id"].as_str().ok_or(("invalid-data", None))?;
    let raw = gh_graphql(repo, SUBMIT, &[("review", id)], &[])?;
    raw.pointer("/data/submitPullRequestReview/pullRequestReview/id")
        .and_then(Value::as_str)
        .ok_or(("invalid-data", None))?;
    let comments = pending["comments"]["nodes"].as_array().map_or(0, Vec::len);
    let body = pending["body"].as_str().unwrap_or_default();
    let summary = usize::from(!crate::shared::formats::schema::js_trim(body).is_empty());
    Ok((comments + summary) as f64)
}
