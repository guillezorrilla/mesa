//! `mesa prs keep`: a finding made mine, so my next finish sends it. One held back is left on the
//! provider again as my Pending draft.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::drafts::DraftInput;
use crate::prs::drafts::findings::{Findings, Stand};
use crate::prs::reach::Reached;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(kept(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn kept(call: &Call) -> Result<ExitCode, Failure> {
    crate::prs::reach::by_a_person("Keeping a finding")?;
    let (project, id) = (call.arg("project"), call.arg("id"));
    let number = crate::prs::reach::number(call.arg("number"));
    let n = crate::shared::formats::js_json::number_text(number);
    let at = crate::prs::reach::reached(call, project)?;
    let mut findings = Findings::open(call, project, number)?;
    let now = match findings.stand(&at, number, id)? {
        Stand::Mine => {
            let message = format!("no finding {id} on #{n} waits for you to decide");
            return Err(Failure::new("not_found", message));
        }
        Stand::Pending(rows, _) => {
            findings.decide(&rows, None)?;
            id.to_owned()
        }
        Stand::Held(rows) => {
            let words = findings.draft(&rows)["body"].clone();
            leave_again(
                &mut findings,
                &rows,
                &at,
                number,
                words.as_str().unwrap_or_default(),
            )?
        }
    };
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("Kept a finding on {project} #{n}"),
        project: Some(project.to_owned()),
        inputs: json!({"project": project, "number": crate::shared::formats::js_json::number(number), "id": id}),
        outputs: json!({"provider": at.provider, "id": now, "pending": true}),
        ..Default::default()
    };
    Ok(crate::receipts::write::recorded(
        call.json,
        json!({"id": now}),
        &format!("Kept {now}: it is your draft now"),
        crate::receipts::write::record_or_warn(call, action),
    ))
}

/// The held finding `rows` left as my Pending draft again with `words`, and decided on; the new
/// draft's id. It stays held when the provider does not take it.
pub(crate) fn leave_again(
    findings: &mut Findings,
    rows: &[usize],
    at: &Reached,
    number: f64,
    words: &str,
) -> Result<String, Failure> {
    let old = findings.draft(rows);
    let to = old["replyTo"].as_str();
    if let Some(to) = to.filter(|to| findings.holds(to)) {
        let id = old["id"].as_str().unwrap_or_default();
        return Err(Failure::usage(format!(
            "{id} answers {to}, which is held back too: keep {to} first"
        )));
    }
    if at.provider == "github" && to.is_none() && !old["path"].is_null() && old["line"].is_null() {
        let id = old["id"].as_str().unwrap_or_default();
        return Err(Failure::usage(format!(
            "the lines {id} is about have changed, so GitHub takes no comment there: write its words where they fit with mesa prs draft, then discard {id}"
        )));
    }
    let made = crate::prs::drafts::leave(at, number, &DraftInput::again(&old, words, to))?;
    let now = made["id"].as_str().unwrap_or_default().to_owned();
    findings.decide(rows, Some(&now))?;
    Ok(now)
}
