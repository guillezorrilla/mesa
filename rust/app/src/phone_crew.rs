//! packages/core/src/phone/serve/crew.ts `answerCrewCall`: a coordinator's crew (its workers and
//! tasks), the open Decision gates, one gate with the Decision model's advice, a gate resolved by
//! the person, and a worker's branch merged; through the owners `mesa tasks`, `gates` and
//! `merge` use (format.rs, decision_evaluate.rs, merge.rs) and the board look (board_look.rs).

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::phone_answer::command;

/// Answers a crew call; `None` for a method that is none.
pub fn answer(call: &Call, asked: &Value) -> Option<Result<Value, String>> {
    let id = asked["id"].as_str().unwrap_or_default();
    Some(match asked["method"].as_str()? {
        "crew" => crew(call, id),
        "gates" => gates(call),
        "gate" => gate(call, id),
        "resolve" => {
            let option = asked["option"].as_str().unwrap_or_default();
            command(call, &["gates", "resolve"], &[id, option]).map(|_| json!({}))
        }
        "merge" => command(call, &["merge"], &[id]).map(|m| {
            let merged = m["merged"] == true;
            let conflicts = if merged {
                json!([])
            } else {
                m["conflicts"].clone()
            };
            json!({"merged": merged, "branch": m["branch"], "conflicts": conflicts})
        }),
        _ => return None,
    })
}

/// taskTitle: a task's spec's first line.
fn title(task: &Value) -> String {
    crate::turns::first_line_of(task["spec"].as_str().unwrap_or_default())
}

/// `tasks.list`, a coordinator's only when given.
fn tasks(call: &Call, coordinator: Option<&str>) -> Result<Vec<Value>, String> {
    let flag = coordinator.map(|c| format!("--coordinator={c}"));
    let mut words = vec!["tasks"];
    words.extend(flag.as_deref());
    let listed = command(call, &words, &[])?;
    Ok(listed["tasks"].as_array().cloned().unwrap_or_default())
}

/// `gates.open`: the open gates, oldest first.
fn open_gates(call: &Call) -> Result<Vec<Value>, String> {
    Ok(command(call, &["gates"], &[])?["gates"]
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// `toPhoneGate`.
fn phone_gate(gate: &Value, title: &str) -> Value {
    json!({"id": gate["id"], "question": gate["question"], "options": gate["options"],
        "task": title, "coordinator": gate.get("coordinator").cloned().unwrap_or(Value::Null)})
}

/// The crew answer: the coordinator's workers (inspect.ts `crew`, crewOf over the board's rows
/// that report to it now, oldest first; no Setup session or run), and its tasks with their gates.
fn crew(call: &Call, id: &str) -> Result<Value, String> {
    crate::phone_answer::known(call, id)?;
    let rows =
        crate::board_look::rows(call, "all").ok_or("mesa phone serve cannot read the board")?;
    let mut children: Vec<&Value> = rows
        .iter()
        .filter(|r| r["managed"] == true && r["parentNow"] == id)
        .collect();
    children.sort_by(|a, b| {
        let at = |r: &Value| r["startedAt"].as_str().unwrap_or_default().to_owned();
        crate::collate::locale_cmp(&at(a), &at(b))
    });
    let workers: Vec<Value> = children
        .into_iter()
        .filter(|r| !internal(r))
        .map(worker)
        .collect();
    let gated = open_gates(call)?;
    let tasks: Vec<Value> = tasks(call, Some(id))?
        .iter()
        .map(|task| {
            let mut row = json!({"id": task["id"], "title": title(task), "state": task["state"],
                "deps": task["deps"]});
            if crate::js_json::truthy(&task["worker"]) {
                row["worker"] = task["worker"].clone();
            }
            if let Some(gate) = gated.iter().rev().find(|g| g["task"] == task["id"]) {
                row["gate"] = gate["id"].clone();
            }
            row
        })
        .collect();
    Ok(json!({"workers": workers, "tasks": tasks}))
}

/// labels.ts `isInternalSession`: a Setup session or a Skill run.
fn internal(row: &Value) -> bool {
    let name = row["name"].as_str().unwrap_or_default();
    let setup = row["kind"] == "terminal"
        && crate::js_json::truthy(&row["parent"])
        && (name == "Setup" || name.starts_with("Setup "));
    setup || row["kind"] == "run"
}

/// `toPhoneWorker`: its task's title or its own, its state, branch and newest report.
fn worker(row: &Value) -> Value {
    let id = row["id"].as_str().unwrap_or_default();
    let title = match row["taskTitle"].as_str().filter(|t| !t.is_empty()) {
        Some(t) => t.to_owned(),
        None => crate::records::title(row, id),
    };
    // labels.ts sessionBranch.
    let branch = [
        &row["gitBranch"],
        &row["worktree"]["branch"],
        &row["pending"]["branch"],
    ]
    .into_iter()
    .find(|b| crate::js_json::truthy(b))
    .cloned()
    .unwrap_or(Value::Null);
    let mut out =
        json!({"id": id, "title": title, "state": row["lastState"]["state"], "branch": branch});
    let report = &row["report"];
    if crate::js_json::truthy(&report["message"]) {
        let mut said =
            json!({"kind": report["kind"], "at": report["at"], "message": report["message"]});
        if crate::js_json::truthy(&report["outcome"]) {
            said["outcome"] = report["outcome"].clone();
        }
        out["report"] = said;
    }
    out
}

/// The gates answer: each open gate with its task's title.
fn gates(call: &Call) -> Result<Value, String> {
    let tasks = tasks(call, None)?;
    let gates: Vec<Value> = open_gates(call)?
        .iter()
        .map(|g| {
            let named = tasks.iter().find(|t| t["id"] == g["task"]).map(title);
            phone_gate(
                g,
                &named.unwrap_or_else(|| g["task"].as_str().unwrap_or_default().to_owned()),
            )
        })
        .collect();
    Ok(json!({"gates": gates}))
}

/// gates.ts `advise` and gate-advice.ts: the gate asked of the Decision model as a next-step
/// choice among its options, on its coordinator's behalf; advice `unavailable` with why when it
/// cannot be asked.
/// shortcut: the model is asked without GATE_ADVICE_MS's deadline; pass one to systemone.rs if a
/// slow model keeps the phone past its 10 s wait.
fn gate(call: &Call, id: &str) -> Result<Value, String> {
    let gate = open_gates(call)?
        .into_iter()
        .find(|g| g["id"] == id)
        .ok_or_else(|| format!("no open gate {id}; see mesa gates"))?;
    let tasks = tasks(call, None)?;
    let title = tasks
        .iter()
        .find(|t| t["id"] == gate["task"])
        .map(title)
        .unwrap_or_else(|| gate["task"].as_str().unwrap_or_default().to_owned());
    let unavailable = |reason: &str| json!({"status": "unavailable", "odds": [], "reason": reason});
    let advice = match gate["coordinator"].as_str() {
        None => unavailable("the task has no coordinator"),
        Some(coordinator) => match evaluate(call, &gate, &title, coordinator) {
            Ok(evaluation) => advice(&gate, &evaluation),
            Err(reason) => unavailable(&reason),
        },
    };
    let mut answer = phone_gate(&gate, &title);
    answer["advice"] = advice;
    Ok(answer)
}

/// gate-advice.ts `gateRequest` asked through service.ts `evaluate` for `coordinator`.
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
        "events": [crate::map::clip(&event, 300)]});
    let dir = crate::profile::path(call, "sessions").ok_or("no profile")?;
    let session = crate::records::get(std::path::Path::new(&dir), coordinator)
        .ok_or_else(|| format!("no session {coordinator}"))?;
    let done = crate::output::quietly(|| {
        crate::decision_evaluate::evaluate(call, &session, &request, false, None)
    });
    match done {
        Some(crate::decision_evaluate::Done::Answer(data, _)) => {
            Ok(data.get("evaluation").cloned().unwrap_or(data))
        }
        Some(crate::decision_evaluate::Done::Refused(_, message)) => Err(message),
        Some(crate::decision_evaluate::Done::Printed(_)) => Err(crate::output::last_failure()
            .map(|(_, m)| m)
            .unwrap_or_default()),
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
        if crate::js_json::truthy(&evaluation[key]) {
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
