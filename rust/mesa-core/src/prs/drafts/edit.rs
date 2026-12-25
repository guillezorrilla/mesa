//! `mesa prs edit-draft`: the words of one of my Pending drafts changed, kept as a connection
//! receipt. A posted comment and another person's are refused, and nothing here posts (ADR-0024). My
//! own edit of a finding makes it mine; an agent's leaves it one.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::drafts::bitbucket::edit_bitbucket;
use crate::prs::drafts::findings::{Findings, Stand, Words, writer};
use crate::prs::drafts::github::edit_github;
use crate::prs::drafts::place::is_summary;
use crate::prs::reach::failure::unwrap;
use crate::prs::receipt::receipt;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(edited(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn edited(call: &Call) -> Result<ExitCode, Failure> {
    let (project, id) = (call.arg("project"), call.arg("id"));
    let number = crate::prs::reach::number(call.arg("number"));
    let text = call.values.value("text").unwrap_or_default();
    if crate::shared::formats::schema::js_trim(text).is_empty() {
        return Err(Failure::usage("a draft needs --text"));
    }
    let at = crate::prs::reach::reached(call, project)?;
    let _acting = crate::prs::list::kept::acting(call, &at, number);
    let mut findings = Findings::open(call, project, number)?;
    let edit = || {
        let edited = if at.provider == "github" {
            edit_github(&at.repo, number, id, text)
        } else {
            edit_bitbucket(&at.repo, number, id, text)
        };
        unwrap(at.cli(), edited)
    };
    let now = match findings.stand(&at, number, id)? {
        Stand::Held(rows) => {
            crate::prs::reach::guard::by_a_person("Editing a finding that is held back")?;
            crate::prs::drafts::keep::leave_again(&mut findings, &rows, &at, number, text)?
        }
        stand => {
            let rows = match stand {
                Stand::Pending(rows, _) => rows,
                _ => Vec::new(),
            };
            let now = match crate::profile::context::agent() {
                // An agent's words are a finding, whoever's draft they are in.
                Some(session) => {
                    let words = Words {
                        session: &session,
                        agent: writer(call, &session),
                        text,
                        score: findings.score(&rows),
                        general: (at.provider == "github").then(|| is_summary(id)),
                    };
                    findings.leaving(words, edit, |id| json!(id))?
                }
                None => edit()?,
            };
            findings.decide(&rows, Some(&now))?;
            now
        }
    };
    let n = crate::shared::formats::js_json::number_text(number);
    let action = receipt(
        project,
        number,
        format!("Edited a pending comment on {project} #{n}"),
        json!({"id": id}),
        json!({"provider": at.provider, "id": now, "pending": true}),
    );
    Ok(crate::receipts::write::recorded(
        call.json,
        json!({"id": now, "body": text}),
        &format!("Edited {now} (pending: only you see it)"),
        crate::receipts::write::record_or_warn(call, action),
    ))
}
