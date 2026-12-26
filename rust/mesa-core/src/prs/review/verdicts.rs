//! `mesa prs verdict` (prs/verdicts.ts): what a review session's round says of an earlier thread of
//! mine, kept in the profile's `prs/<project>/<number>.json`, and the latest of each thread.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::kept_file::kept_file;
use crate::prs::review::caller::{review_caller, target};

/// verdicts.ts VERDICT_STATES.
const VERDICT_STATES: [&str; 3] = ["addressed", "partly", "not"];

pub fn verdict(call: &Call) -> Option<ExitCode> {
    Some(verdicted(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn verdicted(call: &Call) -> Result<ExitCode, Failure> {
    let (project, number) = target(call)?;
    let n = crate::shared::formats::js_json::number_text(number);
    let caller = review_caller(
        call,
        &project,
        number,
        None,
        &format!("a verdict on #{n} comes from a live review session of it in {project}"),
    )?;
    let thread = call.values.value("thread").unwrap_or_default();
    let state = call.values.value("state").unwrap_or_default();
    let note = call.values.value("note").filter(|n| !n.is_empty());
    // decimal(--confidence): a number, else the CLI's usage error.
    let confidence = match call.values.value("confidence").filter(|c| !c.is_empty()) {
        Some(c) => {
            let parsed = crate::shared::formats::schema::js_trim(c)
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite());
            Some(parsed.ok_or_else(|| {
                Failure::new("usage", format!("--confidence must be a number, not {c}"))
            })?)
        }
        None => None,
    };
    if !VERDICT_STATES.contains(&state) {
        let message = format!("--state is one of {}", VERDICT_STATES.join(", "));
        return Err(Failure::new("usage", message));
    }
    if confidence.is_some_and(|c| !(0.0..=1.0).contains(&c)) {
        return Err(Failure::new(
            "usage",
            "--confidence is a number from 0 to 1",
        ));
    }
    if thread.is_empty() {
        return Err(Failure::new("invalid_config", "thread: must not be empty"));
    }
    let mut verdict = Map::new();
    verdict.insert("thread".into(), json!(thread));
    verdict.insert("state".into(), json!(state));
    if let Some(note) = note {
        verdict.insert("note".into(), json!(note));
    }
    if let Some(c) = confidence {
        verdict.insert(
            "confidence".into(),
            crate::shared::formats::js_json::number(c),
        );
    }
    let round = caller["review"]["round"].clone();
    verdict.insert("round".into(), round.clone());
    // Which program it was, as the project's agent can change.
    if let Some(agent) = caller.get("agent") {
        verdict.insert("agent".into(), agent.clone());
    }
    verdict.insert("at".into(), json!(crate::shared::state::now_iso()));
    let file = kept_file(call, &project, number, "json");
    let kept = Value::Object(verdict.clone());
    let changed = crate::shared::state::change_json::<(), ()>(&file, |current| {
        let mut list = current
            .and_then(|c| c["verdicts"].as_array().cloned())
            .unwrap_or_default();
        list.push(kept);
        crate::shared::state::Change::Next(json!({"verdicts": list}), ())
    });
    if !matches!(changed, Some(Ok(()))) {
        return Err(Failure::new(
            "invalid_config",
            format!("{}: does not read as PR comment verdicts", file.display()),
        ));
    }
    let text = format!(
        "{thread}: {state} (round {})",
        crate::shared::formats::js_json::number_text(round.as_f64().unwrap_or_default())
    );
    Ok(say_data(call.json, &Value::Object(verdict), &text))
}

/// verdicts.ts `prVerdicts(...).latest`: each thread's latest verdict, less its thread and time.
/// shortcut: a verdicts file that does not read is read as none; core refuses it.
pub(crate) fn latest(call: &Call, project: &str, number: f64) -> Map<String, Value> {
    let mut latest = Map::new();
    let file = kept_file(call, project, number, "json");
    let read = crate::shared::state::read_json(&file).flatten();
    for v in read
        .iter()
        .flat_map(|r| r["verdicts"].as_array().into_iter().flatten())
    {
        let (Some(thread), Some(map)) = (v["thread"].as_str(), v.as_object()) else {
            continue;
        };
        let mut kept = map.clone();
        kept.shift_remove("thread");
        kept.shift_remove("at");
        latest.insert(thread.to_owned(), Value::Object(kept));
    }
    latest
}
