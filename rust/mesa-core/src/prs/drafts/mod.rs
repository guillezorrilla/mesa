//! `mesa prs draft` (prs/service.ts `draft` over github-draft.ts and bitbucket-drafts.ts): one
//! Pending draft left on a pull request (inline, a reply, or the review summary), kept as a
//! connection receipt, and as a finding when an agent's session leaves it. No one sees a draft until
//! I send the review; nothing here posts, approves or submits (ADR-0024). The phone's reply reads it.

pub(crate) mod bitbucket;
pub mod discard;
pub mod edit;
pub(crate) mod findings;
pub(super) mod github;
pub mod input;
pub mod keep;
mod matching;
pub mod place;
pub(super) mod post;
mod refused;

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::drafts::bitbucket::draft_bitbucket;
use crate::prs::drafts::findings::{Findings, Words, writer};
use crate::prs::drafts::github::draft_github;
use crate::prs::drafts::input::{DRAFT_BAR, DraftInput, check, placed, whole};
use crate::prs::drafts::place::place;
use crate::prs::reach::Reached;
use crate::prs::reach::failure::unwrap;
use crate::prs::receipt::receipt;

pub fn draft(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (project, number) = match crate::prs::reach::target(call)? {
        Ok(target) => target,
        Err(failure) => return Some(failure.answer(json)),
    };
    let text = call.values.value("text")?;
    let read = placed(call, text).and_then(|input| Ok((input, whole(call, "score")?)));
    let (input, score) = match read {
        Ok(read) => read,
        Err(failure) => return Some(failure.answer(json)),
    };
    if let Err(failure) = check(&input, score) {
        return Some(failure.answer(json));
    }
    if let Some(score) = score.filter(|s| *s < DRAFT_BAR) {
        let data = json!({"drafted": false, "score": score as i64, "bar": DRAFT_BAR as i64});
        let text = format!("Not drafted: scored {}, under the bar of 7", score as i64);
        return Some(say_data(json, &data, &text));
    }
    let at = match crate::prs::reach::reach(call, &project)? {
        Ok(at) => at,
        Err(failure) => return Some(failure.answer(json)),
    };
    let _acting = crate::prs::list::kept::acting(call, &at, number);
    // Locked for me too, as a finish writes my summary from what it read.
    let left = Findings::open(call, &project, number).and_then(|mut findings| {
        let write = || leave(&at, number, &input);
        let Some(session) = crate::profile::context::agent() else {
            return write();
        };
        let words = Words {
            session: &session,
            agent: writer(call, &session),
            text: input.text,
            score: score.map_or(Value::Null, |s| json!(s as i64)),
            general: Some(input.path.is_none() && input.reply_to.is_none()),
        };
        findings.leaving(words, write, |d| d["id"].clone())
    });
    let d = match left {
        Ok(d) => d,
        Err(failure) => return Some(failure.answer(json)),
    };
    let mut inputs = Map::new();
    if let Some(path) = input.path {
        inputs.insert("path".into(), json!(path));
        inputs.insert(
            "line".into(),
            input
                .line
                .map(crate::shared::formats::js_json::number)
                .map_or(Value::Null, |l| json!(l)),
        );
        if let Some(from) = input.from {
            inputs.insert("from".into(), crate::shared::formats::js_json::number(from));
        }
        inputs.insert("side".into(), json!(input.side()));
    }
    if let Some(to) = input.reply_to {
        inputs.insert("replyTo".into(), json!(to));
    }
    if let Some(score) = score {
        inputs.insert("score".into(), json!(score as i64));
    }
    let n_text = crate::shared::formats::js_json::number_text(number);
    let action = receipt(
        &project,
        number,
        format!(
            "Drafted a pending comment on {project} #{n_text} ({})",
            place(&d)
        ),
        Value::Object(inputs),
        json!({"provider": at.provider, "id": d["id"], "pending": true}),
    );
    let kept = crate::receipts::write::record(call, action)?;
    let text = format!(
        "Drafted {} at {} (pending: only you see it)",
        d["id"].as_str().unwrap_or_default(),
        place(&d)
    );
    Some(crate::receipts::write::recorded(json, d, &text, kept))
}

/// The provider's draft: GitHub's pending review, or a pending Bitbucket comment.
pub(crate) fn leave(at: &Reached, number: f64, input: &DraftInput) -> Result<Value, Failure> {
    let read = if at.provider == "github" {
        draft_github(&at.repo, number, input)
    } else {
        draft_bitbucket(&at.repo, number, input)
    };
    unwrap(at.cli(), read)
}
