//! `mesa prs discard` (prs/service.ts `discard`): one of my Pending drafts deleted, kept as a
//! connection receipt, or a finding held back dropped from Mesa. A finish takes back an undecided
//! finding's pending copy the same way.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::drafts::bitbucket::discard_bitbucket;
use crate::prs::drafts::findings::{Findings, Stand};
use crate::prs::drafts::github::discard_github;
use crate::prs::reach::Reached;
use crate::prs::reach::failure::{ReadFailure, unwrap};
use crate::prs::receipt::receipt;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(discarded(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn discarded(call: &Call) -> Result<ExitCode, Failure> {
    let (project, id) = (call.arg("project"), call.arg("id"));
    let number = crate::prs::reach::number(call.arg("number"));
    let at = crate::prs::reach::reached(call, project)?;
    let _acting = crate::prs::list::kept::acting(call, &at, number);
    let mut findings = Findings::open(call, project, number)?;
    let take_back = |left: &str| unwrap(at.cli(), take_back(&at, number, id, left));
    match findings.stand(&at, number, id)? {
        Stand::Mine => take_back("")?,
        Stand::Pending(rows, left) => {
            take_back(&left)?;
            findings.decide(&rows, None)?;
        }
        Stand::Held(rows) => {
            crate::prs::reach::guard::by_a_person("Discarding a finding that is held back")?;
            findings.decide(&rows, None)?;
        }
    }
    let n = crate::shared::formats::js_json::number_text(number);
    let action = receipt(
        project,
        number,
        format!("Discarded a pending comment on {project} #{n}"),
        json!({"id": id}),
        json!({"provider": at.provider, "id": id}),
    );
    Ok(crate::receipts::write::recorded(
        call.json,
        json!({"id": id}),
        &format!("Discarded {id}"),
        crate::receipts::write::record_or_warn(call, action),
    ))
}

/// My Pending draft `id` off the provider; a GitHub summary keeps the words `left` of it.
pub(crate) fn take_back(
    reached: &Reached,
    number: f64,
    id: &str,
    left: &str,
) -> Result<(), ReadFailure> {
    if reached.provider == "github" {
        discard_github(&reached.repo, number, id, left)
    } else {
        discard_bitbucket(&reached.repo, number, id)
    }
}
