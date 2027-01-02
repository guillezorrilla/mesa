//! packages/core/src/phone/serve/crew.ts `answerCrewCall`: a coordinator's crew (its workers and
//! tasks), the open Decision gates, one gate with the Decision model's advice, a gate resolved by
//! the person, and a worker's branch merged; through the owners `mesa sessions --children`,
//! `tasks`, `gates`, `gates advise` and `merge` use (sessions/board/crew.rs, format.rs, tasks/gate_advice.rs, sessions/merge.rs).

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::phone::answer::command;

/// Answers a crew call; `None` for a method that is none.
pub fn answer(call: &Call, asked: &Value) -> Option<Result<Value, String>> {
    let id = asked["id"].as_str().unwrap_or_default();
    Some(match asked["method"].as_str()? {
        "crew" => crew(call, id),
        "gates" => gates(call),
        "gate" => command(call, &["gates", "advise"], &[id]).map(|mut g| {
            let advice = g["advice"].take();
            let title = g["title"].as_str().unwrap_or_default().to_owned();
            let mut answer = phone_gate(&g, &title);
            answer["advice"] = advice;
            answer
        }),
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
    crate::agents::reading::turns::first_line_of(task["spec"].as_str().unwrap_or_default())
}

/// `tasks.list`, a coordinator's only when given.
fn tasks(call: &Call, coordinator: Option<&str>) -> Result<Vec<Value>, String> {
    let flag = coordinator.map(|c| format!("--coordinator={c}"));
    let mut words = vec!["tasks", "--full"];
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

/// The crew answer: the coordinator's workers (`mesa sessions <id> --children`; no Setup session
/// or run), and its tasks with their gates.
fn crew(call: &Call, id: &str) -> Result<Value, String> {
    let rows = command(call, &["sessions", "--children"], &[id])?;
    let workers: Vec<Value> = rows
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !internal(r))
        .map(worker)
        .collect();
    let gated = open_gates(call)?;
    let tasks: Vec<Value> = tasks(call, Some(id))?
        .iter()
        .map(|task| phone_task(task, &gated))
        .collect();
    Ok(json!({"workers": workers, "tasks": tasks}))
}

/// `toPhoneTask`: a task's title, state and deps, its worker, the task a follow-up follows, and
/// its newest open gate among `gated`.
fn phone_task(task: &Value, gated: &[Value]) -> Value {
    let mut row = json!({"id": task["id"], "title": title(task), "state": task["state"],
        "deps": task["deps"]});
    for key in ["worker", "follows", "checksPending"] {
        if crate::shared::formats::js_json::truthy(&task[key]) {
            row[key] = task[key].clone();
        }
    }
    if let Some(gate) = gated.iter().rev().find(|g| g["task"] == task["id"]) {
        row["gate"] = gate["id"].clone();
    }
    row
}

/// labels.ts `isInternalSession`: a Setup session or a Skill run.
fn internal(row: &Value) -> bool {
    let name = row["name"].as_str().unwrap_or_default();
    let setup = row["kind"] == "terminal"
        && crate::shared::formats::js_json::truthy(&row["parent"])
        && (name == "Setup" || name.starts_with("Setup "));
    setup || row["kind"] == "run"
}

/// `toPhoneWorker` of a crew row: its task's title or its own, its state, branch and newest report.
fn worker(row: &Value) -> Value {
    let id = row["id"].as_str().unwrap_or_default();
    let title = crate::phone::serve::rows::phone_title(row, id);
    let mut out = json!({"id": id, "title": title, "state": row["lastState"]["state"],
        "branch": row["branch"]});
    if crate::shared::formats::js_json::truthy(&row["agent"]) {
        out["agent"] = row["agent"].clone();
    }
    if row["asking"] == true {
        out["asking"] = json!(true);
    }
    let report = &row["report"];
    if crate::shared::formats::js_json::truthy(&report["message"]) {
        let mut said =
            json!({"kind": report["kind"], "at": report["at"], "message": report["message"]});
        if crate::shared::formats::js_json::truthy(&report["outcome"]) {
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
            let task = tasks.iter().find(|t| t["id"] == g["task"]);
            let named = task.map(title);
            let mut gate = phone_gate(
                g,
                &named.unwrap_or_else(|| g["task"].as_str().unwrap_or_default().to_owned()),
            );
            // A bot's item has a page of its own there.
            if let Some(item) = task.filter(|t| crate::tasks::activity::is_item(t)) {
                gate["item"] = item["id"].clone();
            }
            gate
        })
        .collect();
    Ok(json!({"gates": gates}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_follow_up_task_reaches_the_phone_with_its_worker_and_the_task_it_follows() {
        let task = json!({"id": "t-b", "spec": "Also show depth contours\nin the legend", "state": "running",
            "deps": [], "worker": "a1b2c3d4", "follows": "t-a"});
        let row = phone_task(&task, &[json!({"id": "g-1", "task": "t-b"})]);
        assert_eq!(
            row,
            json!({"id": "t-b", "title": "Also show depth contours", "state": "running",
            "deps": [], "worker": "a1b2c3d4", "follows": "t-a", "gate": "g-1"})
        );
    }
}
