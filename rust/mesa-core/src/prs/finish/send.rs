//! A finished review sent to its provider, and what is out already when that stops halfway.

use serde_json::{Map, Value};

use crate::prs::drafts::bitbucket::create_comment;
use crate::prs::drafts::discard::take_back;
use crate::prs::drafts::findings::Sorted;
use crate::prs::drafts::github::pending_of;
use crate::prs::drafts::input::DraftInput;
use crate::prs::drafts::place::is_summary;
use crate::prs::finish::verdict::Verdict;
use crate::prs::reach::Reached;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::failure::{ReadFailure, brief};
use crate::prs::reach::github::gh_graphql;

const SUBMIT: &str = "mutation($review: ID!, $event: PullRequestReviewEvent!, $body: String) {
  submitPullRequestReview(input: {pullRequestReviewId: $review, event: $event, body: $body}) {
    pullRequestReview { id }
  }
}";

/// A review sent at once, of the commit that was read, for a pull request I have no pending one on.
const REVIEW: &str = "mutation($pr: ID!, $event: PullRequestReviewEvent!, $body: String, $commit: GitObjectID) {
  addPullRequestReview(input: {pullRequestId: $pr, event: $event, body: $body, commitOID: $commit}) {
    pullRequestReview { id }
  }
}";

const STILL: &str = ", and your drafts are still pending";

/// The pending copies of the undecided findings off the provider, an answer before what it answers.
pub(crate) fn clear(at: &Reached, number: f64, sorted: &Sorted) -> Result<(), String> {
    let order = crate::prs::drafts::post::posting_order(sorted.undecided.clone());
    for d in order.iter().rev() {
        let id = d["id"].as_str().unwrap_or_default();
        let mine = sorted.mine.iter().find(|m| m["id"] == id);
        let left = mine.and_then(|m| m["body"].as_str()).unwrap_or_default();
        take_back(at, number, id, left).map_err(|failure| {
            format!(
                "Nothing was sent, as the pending copy of the finding {id} could not be taken back: {}",
                why(at.cli(), failure)
            )
        })?;
    }
    Ok(())
}

/// My pending review submitted, or one sent at once when nothing is pending: one call either way.
pub(crate) fn send_github(
    repo: &str,
    number: f64,
    verdict: Verdict,
    text: Option<&str>,
    mine: &[Value],
    head: Option<&str>,
) -> Result<Map<String, Value>, String> {
    let unsent = |failure| not_sent("The review was not sent", "gh", failure);
    let (pr, pending) = pending_of(repo, number)
        .map_err(|failure| format!("The review was not sent{STILL}: {}", why("gh", failure)))?;
    // A body given replaces the review's own summary, so it carries that too.
    let summary = mine
        .iter()
        .find(|d| d["id"].as_str().is_some_and(is_summary));
    let summary = summary.and_then(|d| d["body"].as_str());
    let body = text.map(|text| match summary {
        Some(summary) => format!("{summary}\n\n{text}"),
        None => text.to_owned(),
    });
    let mut vars = vec![("event", verdict.event())];
    if let Some(body) = &body {
        vars.push(("body", body));
    }
    let review = pending.as_ref().and_then(|p| p["id"].as_str());
    let (query, key) = match review {
        Some(review) => {
            vars.push(("review", review));
            (SUBMIT, "submitPullRequestReview")
        }
        None => {
            vars.push(("pr", &pr));
            vars.extend(head.map(|head| ("commit", head)));
            (REVIEW, "addPullRequestReview")
        }
    };
    let raw = gh_graphql(repo, query, &vars, &[]).map_err(unsent)?;
    match raw["data"][key]["pullRequestReview"]["id"].is_string() {
        true => Ok(Map::new()),
        false => Err(unsent(("invalid-data", None))),
    }
}

/// Bitbucket has no review to submit: the verdict, then my text, then each draft posted. The verdict
/// is first as it is the one most often refused, and with nothing out yet all of it can be sent again.
/// The id each draft was posted under.
pub(crate) fn send_bitbucket(
    repo: &str,
    number: f64,
    verdict: Verdict,
    text: Option<&str>,
    mine: &[Value],
) -> Result<Map<String, Value>, String> {
    let mut out = String::new();
    if let Some((verb, what)) = verdict.twg() {
        let n = crate::shared::formats::js_json::number_text(number);
        twg(&["bitbucket", "pull-requests", verb, &n, "--repo", repo])
            .map_err(|failure| not_sent("Nothing was sent", "twg", failure))?;
        out = format!("{what} was sent, so finish the rest with --as comment. ");
    }
    if let Some(text) = text {
        let input = DraftInput {
            text,
            ..Default::default()
        };
        create_comment(repo, number, &input, false).map_err(|failure| {
            format!(
                "{out}{}",
                not_sent("Your text was not sent", "twg", failure)
            )
        })?;
        out.push_str("Your text was sent, so leave it out when you finish again. ");
    }
    crate::prs::drafts::post::publish_bitbucket(repo, number, mine.to_vec())
        .map_err(|failure| format!("{out}{}", why("twg", failure)))
}

/// `what` did not go out, unless the provider took it and only its answer was lost.
fn not_sent(what: &str, cli: &str, failure: ReadFailure) -> String {
    match failure.0 {
        "timeout" | "invalid-data" => format!(
            "{}, so it may have been sent: look at the pull request before you finish it again",
            why(cli, failure)
        ),
        _ => format!("{what}{STILL}: {}", why(cli, failure)),
    }
}

/// A provider's failure in words.
fn why(cli: &str, (reason, detail): ReadFailure) -> String {
    match (reason, detail.and_then(|d| brief(&d))) {
        (_, Some(detail)) => detail,
        ("timeout", None) => format!("{cli} did not answer in time"),
        (_, None) => format!("{cli} gave an answer Mesa does not read"),
    }
}
