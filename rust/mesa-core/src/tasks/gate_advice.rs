//! `mesa gates advise` (tasks/gates.ts `advise` over gate-advice.ts): an open gate, its task's
//! title, and the Decision model's advice on its options, asked at the next-step site for the
//! task's coordinator (advice only, kept nowhere); `unavailable` with why when it cannot be asked.
//! The phone's gate call reads it through the command (phone/answer/crew.rs).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(advise(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

/// `advise`: the gate with its advice, or core's refusal.
fn advise(call: &Call) -> Result<ExitCode, Failure> {
    let id = call.arg("id");
    let file = crate::profile::context::path_of(call, "tasks");
    let gate = crate::tasks::commands::open_gates(Path::new(&file))?
        .into_iter()
        .find(|g| g["id"] == id);
    let Some(gate) = gate else {
        let message = format!("no open gate {id}; see mesa gates");
        return Err(Failure::new("not_found", message));
    };
    // store.peek(): the file as last written, unsettled.
    let (tasks, _) = crate::tasks::commands::peek(Path::new(&file))?;
    let title = match tasks.iter().find(|t| t["id"] == gate["task"]) {
        Some(task) => {
            crate::agents::reading::turns::first_line_of(task["spec"].as_str().unwrap_or_default())
        }
        None => gate["task"].as_str().unwrap_or_default().to_owned(),
    };
    let unavailable = |reason: &str| json!({"status": "unavailable", "odds": [], "reason": reason});
    let advice = match gate["coordinator"].as_str() {
        None => unavailable("the task has no coordinator"),
        Some(coordinator) => match evaluate(call, &gate, &title, coordinator) {
            Ok(evaluation) => advice(&gate, &evaluation),
            Err(reason) => unavailable(&reason),
        },
    };
    let text = advice_line(&advice);
    let text = format!(
        "{id}  {}\n{text}",
        gate["question"].as_str().unwrap_or_default()
    );
    let mut data = gate;
    data["title"] = json!(title);
    data["advice"] = advice;
    Ok(say_data(call.json, &data, &text))
}

/// The CLI's line: `no advice` and why, else the status, the pick, and each option's odds.
fn advice_line(advice: &Value) -> String {
    if advice["status"] == "unavailable" {
        let why = advice["reason"].as_str().unwrap_or("none came");
        return format!("no advice: {why}");
    }
    let odds: Vec<String> = advice["odds"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| {
            let p = o["p"].as_f64().unwrap_or(0.0);
            // Math.round: halves up.
            let percent = (p * 100.0 + 0.5).floor();
            format!(
                "{} {}%",
                o["option"].as_str().unwrap_or_default(),
                crate::shared::formats::js_json::number_text(percent)
            )
        })
        .collect();
    let pick = advice["pick"]
        .as_str()
        .map(|p| format!(": {p}"))
        .unwrap_or_default();
    format!(
        "{}{pick} ({})",
        advice["status"].as_str().unwrap_or_default(),
        odds.join(", ")
    )
}

/// gate-advice.ts `gateRequest` asked through service.ts `evaluate` for `coordinator`.
/// shortcut: asked without ON_DEMAND_MS's (or the phone's GATE_ADVICE_MS) deadline; pass one to
/// decisions/evaluate.rs if a slow model keeps a caller waiting.
fn evaluate(call: &Call, gate: &Value, title: &str, coordinator: &str) -> Result<Value, String> {
    let options = gate["options"].as_array().cloned().unwrap_or_default();
    let candidates: Vec<Value> = options
        .iter()
        .enumerate()
        .map(|(i, step)| json!({"id": format!("option-{}", i + 1), "step": step}))
        .collect();
    let question = gate["question"].as_str().unwrap_or_default();
    let event = format!("A person must decide, for task \"{title}\": {question}");
    let request = json!({"site": "next-step", "candidates": candidates,
        "events": [crate::vault::map::clip(&event, 300)]});
    let dir = crate::profile::context::path_of(call, "sessions");
    let session = crate::sessions::record::store::get(std::path::Path::new(&dir), coordinator)
        .ok_or_else(|| format!("no session {coordinator}"))?;
    let done = crate::cli::output::quietly(|| {
        crate::decisions::evaluate::evaluate(call, &session, &request, false, None)
    });
    match done {
        Some(crate::decisions::evaluate::Done::Answer(data, _)) => {
            Ok(data.get("evaluation").cloned().unwrap_or(data))
        }
        Some(crate::decisions::evaluate::Done::Refused(_, message)) => Err(message),
        Some(crate::decisions::evaluate::Done::Printed(_)) => {
            Err(crate::cli::output::last_failure()
                .map(|(_, m)| m)
                .unwrap_or_default())
        }
        None => Err("the Decision model could not be asked here".into()),
    }
}

/// gate-advice.ts `gateAdvice`: the evaluation read back onto the gate's options.
fn advice(gate: &Value, evaluation: &Value) -> Value {
    let options = gate["options"].as_array().cloned().unwrap_or_default();
    let slug = |i: usize| format!("option-{}", i + 1);
    let odds = evaluation["probabilities"].as_object();
    let mut out = json!({"status": evaluation["status"]});
    if let Some(i) = (0..options.len()).find(|i| evaluation["answer"] == slug(*i)) {
        out["pick"] = options[i].clone();
    }
    out["odds"] = match odds {
        Some(p) => options
            .iter()
            .enumerate()
            .map(|(i, option)| json!({"option": option, "p": p.get(&slug(i)).cloned().unwrap_or(json!(0))}))
            .collect(),
        None => json!([]),
    };
    if let Some(defer) = odds.and_then(|p| p.get("defer")) {
        out["defer"] = defer.clone();
    }
    for key in ["model", "reason"] {
        if crate::shared::formats::js_json::truthy(&evaluation[key]) {
            out[key] = evaluation[key].clone();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advice_reads_the_options_back() {
        let gate = json!({"options": ["metres", "feet"]});
        let evaluation = json!({"status": "accepted", "answer": "option-2",
            "probabilities": {"option-1": 0.2, "option-2": 0.7, "defer": 0.1}, "model": "m"});
        assert_eq!(
            advice(&gate, &evaluation),
            json!({"status": "accepted", "pick": "feet",
                "odds": [{"option": "metres", "p": 0.2}, {"option": "feet", "p": 0.7}],
                "defer": 0.1, "model": "m"})
        );
    }
}
