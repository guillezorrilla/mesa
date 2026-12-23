//! `mesa advisor correct`: what the person says in the place of an advisor's answer, for the session
//! that asked and for the advisor's memory.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::advisor::questions::answer::persons;
use crate::bots::advisor::questions::reply::{deliver, noun, told};
use crate::bots::advisor::store::{self, said};
use crate::bots::store as bots;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::js_json::str_of;

/// A correction is kept in the advisor's memory, whose lines are short.
const CORRECTION_CHARS: usize = 300;

/// `mesa advisor correct`: what the person says in the place of an answer of the advisor.
pub(crate) fn correct(call: &Call) -> Result<ExitCode, Failure> {
    persons("correcting an advisor")?;
    let config = crate::profile::config::opened(call)?;
    let right = said(
        &config,
        "a correction",
        call.arg("correction"),
        CORRECTION_CHARS,
    )?;
    let entry = store::get(call, call.arg("id"))?;
    let id = str_of(&entry, "id");
    // Settled by the advisor: the person does not correct themselves.
    let its = |entry: &Value| {
        !store::waits(entry) && entry["state"] != "needs-you" && entry.get("person").is_none()
    };
    let settled = store::settle(call, &entry["id"], its, |entry| {
        entry["correction"] = json!({"text": right, "at": crate::shared::state::now_iso()});
        if entry["kind"] == store::PLAN {
            entry["state"] = json!("change");
        }
    })?;
    let settled = settled
        .ok_or_else(|| Failure::usage(format!("{id} has no answer of an advisor to correct")))?;
    let mut warnings = Vec::new();
    if let Some(advisor) = bots::by_id(&bots::list(call)?, &entry["advisor"]) {
        let about = match str_of(&entry, "kind") {
            store::PULL => format!("PR #{} of {}", entry["pr"], str_of(&entry, "project")),
            _ => crate::shared::text::untrusted::short(str_of(&entry, "text"), 120)
                .unwrap_or_default(),
        };
        let fact = format!("The person corrected my answer on \"{about}\": {right}");
        let name = str_of(advisor, "name");
        if let Err(failure) = crate::bots::note::memory::add(call, &config, name, &fact) {
            warnings.push(format!("{name} does not remember it: {}", failure.message));
        }
    }
    let what = match settled["kind"].as_str() {
        Some(store::PLAN) => ". Change no more files: send the changed plan with mesa advisor plan",
        _ => "",
    };
    let prompt = format!(
        "[mesa] The person corrects what your advisor said to your {} {id}: {right}{what}",
        noun(&entry)
    );
    warnings.extend(deliver(call, &settled, &prompt, true)?);
    let warning = (!warnings.is_empty()).then(|| warnings.join("; "));
    Ok(told(call, &settled, format!("corrected {id}"), warning))
}
