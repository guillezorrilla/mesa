//! `mesa reports reply` (reports/report-delivery.ts `reply`): a worker's open question answered,
//! claimed in the ledger first, then typed into the worker as `mesa send` types (sessions/input/send.rs); a send
//! that does not go opens it again.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::input::send::Flags;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(
        match replied(
            call,
            call.one("question")?,
            call.one("answer")?,
            Flags {
                asks: true,
                ..Default::default()
            },
        )? {
            Ok((data, text)) => say_data(call.json, &data, &text),
            Err(failure) => failure.answer(call.json),
        },
    )
}

/// The open question `id` answered with `answer`, and what is said of it.
pub(crate) fn replied(
    call: &Call,
    id: &str,
    answer: &str,
    flags: Flags,
) -> Option<Result<(Value, String), Failure>> {
    let reports = crate::profile::context::path(call, "reports")?;
    let file = Path::new(&reports);
    let state = match crate::reports::ledger::read(file)? {
        Ok(state) => state.unwrap_or(json!({})),
        Err(message) => return Some(Err(Failure::new("invalid_config", message))),
    };
    let questions = state["questions"].as_array().cloned().unwrap_or_default();
    let Some(asked) = questions.iter().find(|q| q["id"] == id) else {
        let message = format!("no question {id}; see mesa reports");
        return Some(Err(Failure::new("not_found", message)));
    };
    if let Some(at) = asked["answeredAt"].as_str().filter(|a| !a.is_empty()) {
        return Some(Err(Failure::usage(format!(
            "question {id} was answered at {at}"
        ))));
    }
    if crate::shared::formats::schema::js_trim(answer).is_empty() {
        return Some(Err(Failure::usage("the answer is empty")));
    }
    let sessions = crate::profile::context::path(call, "sessions")?;
    let dir = Path::new(&sessions);
    let (caller, in_window) = crate::sessions::input::send::caller(call, dir)?;
    let child = asked["child"].as_str()?.to_owned();
    // Its worker's parent now: the one it asked, or that one's resume or handoff successor.
    let records: Vec<Value> = crate::sessions::record::store::readable(dir)?
        .into_iter()
        .map(Value::Object)
        .collect();
    let parent = crate::sessions::board::successors::parent_now(&records, &child)
        .unwrap_or_else(|| asked["parent"].as_str().unwrap_or_default().to_owned());
    let caller_id = caller
        .as_ref()
        .and_then(|c| c["id"].as_str())
        .map(str::to_owned);
    if in_window && caller_id.as_deref() != Some(parent.as_str()) {
        let message =
            format!("question {id} is for session {parent}; only it, or a person, answers it");
        return Some(Err(Failure::usage(message)));
    }
    // Claimed first, under the lock, so two replies never both reach the worker.
    let answered = json!({
        "answer": answer,
        "answeredAt": crate::shared::state::now_iso(),
        "answeredBy": caller_id.as_deref().unwrap_or("person"),
    });
    let claimed = crate::reports::ledger::change(file, |mut state| {
        let questions = state["questions"].as_array()?.clone();
        let Some(found) = questions.iter().find(|q| q["id"] == id) else {
            return Some((state, None));
        };
        if found["answeredAt"].as_str().is_some_and(|a| !a.is_empty()) {
            return Some((state, None));
        }
        let mut question = found.clone();
        for (k, v) in answered.as_object()? {
            question[k] = v.clone();
        }
        let pending = state["pending"].as_array().cloned().unwrap_or_default();
        let report = pending.iter().find(|r| r["question"] == id).cloned();
        state["questions"] = json!(
            questions
                .iter()
                .map(|q| if q["id"] == id {
                    question.clone()
                } else {
                    q.clone()
                })
                .collect::<Vec<_>>()
        );
        state["pending"] = json!(
            pending
                .into_iter()
                .filter(|r| r["question"] != id)
                .collect::<Vec<_>>()
        );
        Some((state, Some((question, report))))
    });
    let (question, report) = match claimed {
        None => return Some(Err(crate::profile::fresh::unchanged(file))),
        Some(Ok(Some(claim))) => claim,
        Some(Ok(None)) => {
            return Some(Err(Failure::usage(format!(
                "question {id} was answered meanwhile"
            ))));
        }
        Some(Err(message)) => return Some(Err(Failure::new("invalid_config", message))),
    };
    let prompt = format!("[mesa] answer to your question {id}:\n{answer}");
    let refused = match crate::sessions::input::send::sent_with(call, &child, &prompt, None, flags)?
    {
        Ok(sent) => {
            let data = json!({"question": question, "sent": sent.result, "receipt": sent.receipt});
            let mut text = format!("answered {id} in {child}");
            let mut data = data;
            crate::cli::output::add_warning(&mut data, &mut text, sent.warning);
            return Some(Ok((data, text)));
        }
        Err(refused) => refused,
    };
    // reopen: the question open again, with the report it took.
    crate::reports::ledger::change(file, |mut state| {
        let mut open = question.clone();
        for key in ["answer", "answeredAt", "answeredBy"] {
            open.as_object_mut()?.remove(key);
        }
        let questions: Vec<Value> = state["questions"]
            .as_array()?
            .iter()
            .map(|q| {
                if q["id"] == id {
                    open.clone()
                } else {
                    q.clone()
                }
            })
            .collect();
        state["questions"] = json!(questions);
        if let Some(report) = report {
            let pending = state["pending"].as_array().cloned().unwrap_or_default();
            state["pending"] = json!(crate::reports::ledger::add_report(&pending, report));
        }
        Some((state, ()))
    });
    let crate::sessions::input::send::Refused::Failed(failure) = refused;
    Some(Err(failure))
}
