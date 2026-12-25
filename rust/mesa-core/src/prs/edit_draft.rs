//! `mesa prs edit-draft`: the words of one of my Pending drafts changed, kept as a connection
//! receipt. A posted comment and another person's are refused, and nothing here posts (ADR-0024).

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::drafts::{DraftInput, create_comment, delete_comment, drafts_bitbucket};
use crate::prs::list::Failure as ReadFailure;
use crate::prs::reach::{gh_graphql, unwrap};
use crate::prs::show::SUMMARY_PREFIX;

const COMMENT: &str = "mutation($id: ID!, $body: String!) {
  updatePullRequestReviewComment(input: {pullRequestReviewCommentId: $id, body: $body}) {
    pullRequestReviewComment { id }
  }
}";

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.one("project")?;
    let number = crate::prs::reach::number(call.one("number")?);
    let id = call.one("id")?;
    let text = call.values.value("text")?;
    if crate::shared::formats::schema::js_trim(text).is_empty() {
        return Some(Failure::usage("a draft needs --text").answer(json));
    }
    let at = match crate::prs::reach::reach(call, project)? {
        Ok(at) => at,
        Err(failure) => return Some(failure.answer(json)),
    };
    let edited = if at.provider == "github" {
        edit_github(&at.repo, number, id, text)
    } else {
        edit_bitbucket(&at.repo, number, id, text)
    };
    let now = match unwrap(at.cli(), edited) {
        Ok(now) => now,
        Err(failure) => return Some(failure.answer(json)),
    };
    let n = crate::shared::formats::js_json::number_text(number);
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("Edited a pending comment on {project} #{n}"),
        project: Some(project.to_owned()),
        inputs: json!({"project": project, "number": crate::shared::formats::js_json::number(number), "id": id}),
        outputs: json!({"provider": at.provider, "id": now, "pending": true}),
        ..Default::default()
    };
    let kept = crate::receipts::write::record(call, action)?;
    Some(crate::receipts::write::recorded(
        json,
        json!({"id": now, "body": text}),
        &format!("Edited {now} (pending; submit it on the provider)"),
        kept,
    ))
}

/// The comment, or the review's summary, changed in place in my pending review; its id.
fn edit_github(repo: &str, number: f64, id: &str, text: &str) -> Result<String, ReadFailure> {
    crate::prs::drafts::own_github(repo, number, id)?;
    let (raw, changed) = match id.strip_prefix(SUMMARY_PREFIX) {
        Some(review) => (
            gh_graphql(
                repo,
                crate::prs::drafts::SUMMARY,
                &[("review", review), ("body", text)],
                &[],
            )?,
            "/data/updatePullRequestReview/pullRequestReview/id",
        ),
        None => (
            gh_graphql(repo, COMMENT, &[("id", id), ("body", text)], &[])?,
            "/data/updatePullRequestReviewComment/pullRequestReviewComment/id",
        ),
    };
    raw.pointer(changed)
        .and_then(Value::as_str)
        .ok_or(("invalid-data", None))?;
    Ok(id.to_owned())
}

/// A pending copy with the new words, then the old one deleted; the copy's id. twg can change a
/// comment in place but does not say that a pending one stays pending, so Mesa never asks it to.
fn edit_bitbucket(repo: &str, number: f64, id: &str, text: &str) -> Result<String, ReadFailure> {
    let drafts = drafts_bitbucket(repo, number)?;
    let old = drafts.iter().find(|d| d["id"] == id);
    let old = old.ok_or_else(|| crate::prs::drafts::not_mine(id, number))?;
    if let Some(reply) = drafts.iter().find(|d| d["replyTo"] == id) {
        let reply = reply["id"].as_str().unwrap_or_default();
        let message = format!(
            "your draft {reply} answers {id}, which Bitbucket can only replace: discard {reply} first"
        );
        return Err(("refused", Some(message)));
    }
    let input = DraftInput::again(old, text, old["replyTo"].as_str());
    let made = create_comment(repo, number, &input, true)?;
    let new = made["id"].as_str().ok_or(("invalid-data", None))?;
    delete_comment(repo, number, id).map_err(|(reason, detail)| {
        let why = detail.map(|d| format!(": {d}")).unwrap_or_default();
        let left = format!("{new} has the new words, but {id} was not deleted, discard it{why}");
        (reason, Some(left))
    })?;
    Ok(new.to_owned())
}
