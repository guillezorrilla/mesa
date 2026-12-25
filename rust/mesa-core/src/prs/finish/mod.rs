//! `mesa prs finish`: my review of a pull request sent with a verdict, as a comment, an approval or a
//! request for changes, by a person alone (ADR-0024). My Pending drafts go with it. A finding nobody
//! decided on never does: Mesa keeps its words, takes its pending copy back, and only then submits.

mod send;
mod verdict;

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::impact::report::counted;
use crate::prs::drafts::findings::{Findings, Sorted};
use crate::prs::finish::send::{clear, send_bitbucket, send_github};
use crate::prs::finish::verdict::Verdict;
use crate::prs::reach::Reached;
use crate::prs::receipt::receipt;
use crate::prs::show::PrRead;

/// The most comments of a pending review one read of it gives (prs/show/github.rs, prs/drafts/github.rs).
const READ: usize = 100;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(finished(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn finished(call: &Call) -> Result<ExitCode, Failure> {
    crate::prs::reach::guard::by_a_person("Finishing a review")?;
    let project = call.arg("project");
    let number = crate::prs::reach::number(call.arg("number"));
    let n = crate::shared::formats::js_json::number_text(number);
    let verdict = Verdict::named(call.values.value("as").unwrap_or_default())?;
    let given = call.values.value("text").unwrap_or_default();
    let text = Some(given.trim()).filter(|t| !t.is_empty());
    let at = crate::prs::reach::reached(call, project)?;
    let _acting = crate::prs::list::kept::acting(call, &at, number);
    let mut findings = Findings::open(call, project, number)?;
    let read = crate::prs::show::fetch(&at, number)?;
    let head = read.detail.get("headSha").cloned().unwrap_or_default();
    let name = format!("{project} #{n}");
    crate::prs::head::as_shown(call, head.as_str(), &name, "nothing was sent")?;
    let drafts = read.drafts();
    if at.provider == "github" && findings.any() && drafts.len() >= READ {
        return Err(Failure::usage(format!(
            "you have {READ} drafts or more on #{n}, too many for Mesa to tell which are findings: discard some, or finish it on GitHub"
        )));
    }
    let sorted = findings.sort(&drafts);
    allowed(&at, &read, &n, verdict, text, &sorted)?;

    findings.hold(&sorted, &head)?;
    let held = sorted.undecided.len();
    let sent = clear(&at, number, &sorted).and_then(|()| match at.provider {
        "github" => send_github(&at.repo, number, verdict, text, &sorted.mine, head.as_str()),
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
    // Answers alone are no review, as on the provider (prs/changes/since/reviewed.rs).
    let reviewed = verdict != Verdict::Comment
        || text.is_some()
        || sorted.mine.iter().any(|d| d["replyTo"].is_null());
    let kept = head.as_str().filter(|_| reviewed).map_or(Ok(()), |head| {
        crate::prs::changes::since::reviewed::finished(call, project, number, head)
    });
    let untidy = findings.sent(&posted).and(kept).err();
    let untidy = untidy.map(|failure| failure.message);

    let comments = sorted.mine.len();
    let data = json!({"verdict": verdict.name(), "text": text.is_some(), "comments": comments, "heldBack": held});
    let mut outputs = data.clone();
    outputs["provider"] = json!(at.provider);
    let action = receipt(
        project,
        number,
        format!("Finished the review of {name} ({})", verdict.name()),
        json!({"as": verdict.name()}),
        outputs,
    );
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

fn findings_of(held: usize) -> String {
    let verb = if held == 1 { "was" } else { "were" };
    format!(
        "{} you have not decided on {verb}",
        counted(held, "finding")
    )
}
