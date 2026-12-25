//! `mesa prs finish`: my review of a pull request sent with a verdict, as a comment, an approval or a
//! request for changes, by a person alone (ADR-0024). My Pending drafts go with it. A finding nobody
//! decided on never does: Mesa keeps its words, takes its pending copy back, and only then submits.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::impact::report::counted;
use crate::prs::drafts::discard::take_back;
use crate::prs::drafts::findings::{Findings, Sorted, is_summary};
use crate::prs::drafts::{DraftInput, create_comment, pending_of};
use crate::prs::list::Failure as ReadFailure;
use crate::prs::reach::{Reached, gh_graphql, twg};
use crate::prs::show::PrRead;

const SUBMIT: &str = "mutation($review: ID!, $event: PullRequestReviewEvent!, $body: String) {
  submitPullRequestReview(input: {pullRequestReviewId: $review, event: $event, body: $body}) {
    pullRequestReview { id }
  }
}";
/// A review sent at once, for a pull request I have no pending one on.
const REVIEW: &str = "mutation($pr: ID!, $event: PullRequestReviewEvent!, $body: String) {
  addPullRequestReview(input: {pullRequestId: $pr, event: $event, body: $body}) {
    pullRequestReview { id }
  }
}";
/// The most comments of a pending review one read of it gives (prs/show/github.rs, prs/drafts.rs).
const READ: usize = 100;

#[derive(Clone, Copy, PartialEq)]
enum Verdict {
    Comment,
    Approve,
    Changes,
}

impl Verdict {
    fn named(name: &str) -> Result<Self, Failure> {
        match name {
            "comment" => Ok(Self::Comment),
            "approve" => Ok(Self::Approve),
            "changes" => Ok(Self::Changes),
            _ => Err(Failure::usage("--as is comment, approve or changes")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Comment => "comment",
            Self::Approve => "approve",
            Self::Changes => "changes",
        }
    }

    /// GitHub's PullRequestReviewEvent.
    fn event(self) -> &'static str {
        match self {
            Self::Comment => "COMMENT",
            Self::Approve => "APPROVE",
            Self::Changes => "REQUEST_CHANGES",
        }
    }

    /// twg's own call for it, and what that sends; a Bitbucket comment has none.
    fn twg(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Comment => None,
            Self::Approve => Some(("approve", "The approval")),
            Self::Changes => Some(("request-changes", "The request for changes")),
        }
    }

    fn done(self) -> &'static str {
        match self {
            Self::Comment => "Commented on",
            Self::Approve => "Approved",
            Self::Changes => "Requested changes on",
        }
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(finished(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn finished(call: &Call) -> Result<ExitCode, Failure> {
    crate::prs::reach::by_a_person("Finishing a review")?;
    let project = call.arg("project");
    let number = crate::prs::reach::number(call.arg("number"));
    let n = crate::shared::formats::js_json::number_text(number);
    let verdict = Verdict::named(call.values.value("as").unwrap_or_default())?;
    let given = call.values.value("text").unwrap_or_default();
    let text = Some(given.trim()).filter(|t| !t.is_empty());
    let at = crate::prs::reach::reached(call, project)?;
    let mut findings = Findings::open(call, project, number)?;
    let read = crate::prs::show::fetch(&at, number)?;
    let drafts = read.detail["drafts"].as_array().cloned();
    let drafts = drafts.unwrap_or_default();
    if at.provider == "github" && findings.any() && drafts.len() >= READ {
        return Err(Failure::usage(format!(
            "you have {READ} drafts or more on #{n}, too many for Mesa to tell which are findings: discard some, or finish it on GitHub"
        )));
    }
    let sorted = findings.sort(&drafts);
    allowed(&at, &read, &n, verdict, text, &sorted)?;

    let head = read.detail.get("headSha").cloned().unwrap_or_default();
    findings.hold(&sorted, &head)?;
    let held = sorted.undecided.len();
    let sent = clear(&at, number, &sorted).and_then(|()| match at.provider {
        "github" => send_github(&at.repo, number, verdict, text, &sorted.mine),
        _ => send_bitbucket(&at.repo, number, verdict, text, &sorted.mine),
    });
    let posted = sent.map_err(|why| {
        let kept = match held {
            0 => String::new(),
            _ => format!(
                ". {} not sent, and mesa prs show lists them",
                findings_of(held)
            ),
        };
        Failure::internal(format!("{why}{kept}"))
    })?;
    // The review is out, whatever becomes of the file: a finding left in it is matched by its draft.
    // Answers alone are no review, as on the provider (prs/since/reviewed.rs).
    let reviewed = verdict != Verdict::Comment
        || text.is_some()
        || sorted.mine.iter().any(|d| d["replyTo"].is_null());
    let head = read.detail.get("headSha").and_then(Value::as_str);
    let kept = head.filter(|_| reviewed).map_or(Ok(()), |head| {
        crate::prs::since::reviewed::finished(call, project, number, head)
    });
    let untidy = findings.sent(&posted).and(kept).err();
    let untidy = untidy.map(|failure| failure.message);

    let comments = sorted.mine.len();
    let data = json!({"verdict": verdict.name(), "text": text.is_some(), "comments": comments, "heldBack": held});
    let mut outputs = data.clone();
    outputs["provider"] = json!(at.provider);
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("Finished the review of {project} #{n} ({})", verdict.name()),
        project: Some(project.to_owned()),
        inputs: json!({"project": project, "number": crate::shared::formats::js_json::number(number), "as": verdict.name()}),
        outputs,
        ..Default::default()
    };
    let mut said = format!(
        "{} #{n}, with {}",
        verdict.done(),
        counted(comments, "draft")
    );
    if held > 0 {
        said.push_str(&format!(
            "; {} held back, which mesa prs show lists",
            counted(held, "finding")
        ));
    }
    let receipt = crate::receipts::write::record_hiding(call, given, action);
    Ok(crate::receipts::write::recorded(
        call.json,
        data,
        &said,
        crate::receipts::write::also(receipt, untidy),
    ))
}

/// What a review cannot be, said before anything is written.
fn allowed(
    at: &Reached,
    read: &PrRead,
    n: &str,
    verdict: Verdict,
    text: Option<&str>,
    sorted: &Sorted,
) -> Result<(), Failure> {
    let refused = |message: String| Err(Failure::usage(message));
    if verdict != Verdict::Comment && read.pr.author == read.me {
        return refused(format!(
            "#{n} is your own pull request: you can only finish with a comment"
        ));
    }
    if verdict != Verdict::Comment && read.pr.state != "open" {
        return refused(format!(
            "#{n} is {}: you can only finish with a comment",
            read.pr.state
        ));
    }
    if verdict != Verdict::Approve && text.is_none() && sorted.mine.is_empty() {
        let waiting = match sorted.undecided.len() {
            0 => String::new(),
            some => format!(
                "; {} for you to decide, and mesa prs keep makes one yours",
                match some {
                    1 => "1 finding waits".to_owned(),
                    _ => format!("{some} findings wait"),
                }
            ),
        };
        return refused(format!(
            "there is nothing to send: pass --text, or leave a draft first{waiting}"
        ));
    }
    match orphan(at, read, sorted) {
        Some((mine, finding)) => refused(format!(
            "your draft {mine} answers the finding {finding}, which you have not decided on: keep {finding} or discard {mine} first"
        )),
        None => Ok(()),
    }
}

/// A draft of mine that answers an undecided finding, which would go from under it, and the finding.
fn orphan<'a>(at: &Reached, read: &PrRead, sorted: &'a Sorted) -> Option<(&'a str, &'a str)> {
    sorted.mine.iter().find_map(|d| {
        let to = d["replyTo"].as_str()?;
        // GitHub names the thread, not the comment: one nobody else sees begins with a draft, which
        // is known by its place.
        let unseen = at.provider == "github" && !read.threads.iter().any(|t| t["id"] == to);
        let finding = sorted.undecided.iter().find(|f| {
            f["id"] == to
                || (unseen
                    && f["replyTo"].is_null()
                    && f["path"] == d["path"]
                    && f["line"] == d["line"]
                    && f["side"] == d["side"])
        })?;
        Some((d["id"].as_str()?, finding["id"].as_str()?))
    })
}

/// The pending copies of the undecided findings off the provider, an answer before what it answers.
fn clear(at: &Reached, number: f64, sorted: &Sorted) -> Result<(), String> {
    let order = crate::prs::publish::posting_order(sorted.undecided.clone());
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
fn send_github(
    repo: &str,
    number: f64,
    verdict: Verdict,
    text: Option<&str>,
    mine: &[Value],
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
fn send_bitbucket(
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
    crate::prs::publish::publish_bitbucket(repo, number, mine.to_vec())
        .map_err(|failure| format!("{out}{}", why("twg", failure)))
}

const STILL: &str = ", and your drafts are still pending";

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
    match (reason, detail.filter(|d| !d.is_empty())) {
        (_, Some(detail)) => detail,
        ("timeout", None) => format!("{cli} did not answer in time"),
        (_, None) => format!("{cli} gave an answer Mesa does not read"),
    }
}

fn findings_of(held: usize) -> String {
    let verb = if held == 1 { "was" } else { "were" };
    format!(
        "{} you have not decided on {verb}",
        counted(held, "finding")
    )
}
