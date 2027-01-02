//! What happened to a bot's item, kept on its Task as `activity` and written only by Mesa: each
//! write of the file brings it up to date with the task and its gates (`note`), and settling a
//! running one adds what its worker asked and how it ended. A Task with no `number` keeps none.

use serde_json::{Value, json};

use crate::shared::formats::schema::{Enum, S, Time, list, obj, opt, text};
use crate::shared::text::untrusted::short;

/// Who an entry is by when no session is.
pub(crate) const PERSON: &str = "person";
const LINE_CHARS: usize = 200;

pub(crate) fn schema() -> S {
    let kinds = &[
        "added", "state", "started", "finished", "link", "question", "answered", "gate", "decided",
        "comment", "handed",
    ];
    list(obj(vec![
        ("at", Time),
        ("kind", Enum(kinds)),
        ("by", opt(text())),
        ("from", opt(text())),
        ("to", opt(text())),
        ("worker", opt(text())),
        ("outcome", opt(Enum(&["succeeded", "failed"]))),
        ("question", opt(text())),
        ("gate", opt(text())),
        ("option", opt(text())),
        ("recommend", opt(text())),
        ("url", opt(text())),
        ("link", opt(text())),
        // Of `handed`: the bot that had it, and the one that has it now; none for the person.
        ("fromBot", opt(text())),
        ("bot", opt(text())),
        ("text", opt(text())),
        // What a comment came with (sessions/input/chat/attachments.rs).
        (
            "files",
            opt(list(obj(vec![("name", text()), ("path", text())]))),
        ),
    ]))
}

/// Whether `task` is a bot's item.
pub(crate) fn is_item(task: &Value) -> bool {
    task.get("number").is_some()
}

/// Who runs this mesa: its window's session, else the person.
pub(crate) fn actor() -> String {
    crate::profile::context::window_id().unwrap_or_else(|| PERSON.to_owned())
}

/// The first line of `text`, as an entry keeps it.
pub(crate) fn line(text: &Value) -> String {
    let first = crate::agents::reading::turns::first_line_of(text.as_str().unwrap_or_default());
    short(&first, LINE_CHARS).unwrap_or_default()
}

pub(crate) fn entries(task: &Value) -> &[Value] {
    task["activity"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub(crate) fn add(task: &mut Value, entry: Value) {
    if !is_item(task) {
        return;
    }
    // What asks the person brings back an item they put aside.
    if matches!(entry["kind"].as_str(), Some("gate" | "question" | "handed")) {
        crate::bots::items::snooze::end(task);
    }
    match task.get_mut("activity").and_then(Value::as_array_mut) {
        Some(activity) => activity.push(entry),
        None => task["activity"] = json!([entry]),
    }
}

/// Makes `task`, about to join `tasks`, an item: the profile's next number, and who added it.
pub(crate) fn begin(task: &mut Value, tasks: &[Value], title: &str) {
    // Tasks are never removed, so a number is never given twice.
    let last = tasks.iter().filter_map(|t| t["number"].as_u64()).max();
    task["title"] = json!(title);
    task["number"] = json!(last.unwrap_or(0) + 1);
    let added =
        json!({"at": task["createdAt"], "kind": "added", "by": actor(), "to": task["state"]});
    add(task, added);
}

fn has(task: &Value, kind: &str, key: &str, value: &Value) -> bool {
    let mut entries = entries(task).iter();
    entries.any(|e| e["kind"] == kind && e[key] == *value)
}

/// The activity of each item of `tasks` brought up to date at `now`: its gates, the worker it
/// has and the state it is in, when they are not what its entries last said. `by` made the change.
pub(crate) fn note(tasks: &mut [Value], gates: &[Value], by: Option<&str>, now: &str) {
    let signed = |mut entry: Value| {
        if let Some(by) = by {
            entry["by"] = json!(by);
        }
        entry
    };
    for task in tasks.iter_mut().filter(|t| is_item(t)) {
        let own = task["id"].clone();
        for gate in gates.iter().filter(|g| g["task"] == own) {
            let id = &gate["id"];
            if !has(task, "gate", "gate", id) {
                let by = gate["by"].as_str().unwrap_or(PERSON);
                let mut asked = json!({"at": gate["at"], "kind": "gate", "by": by, "gate": id,
                    "text": line(&gate["question"])});
                if let Some(option) = gate.get("recommend") {
                    asked["recommend"] = option.clone();
                }
                add(task, asked);
            }
            if gate.get("resolvedAt").is_some() && !has(task, "decided", "gate", id) {
                let decided = json!({"at": gate["resolvedAt"], "kind": "decided", "by": PERSON,
                    "gate": id, "option": gate["option"]});
                add(task, decided);
            }
        }
        let last = |key: &str, task: &Value| {
            let mut entries = entries(task).iter().rev();
            entries.find_map(|e| e.get(key).cloned())
        };
        let worker = task["worker"].clone();
        if (task["startedAt"].is_string() || task["state"] == "running")
            && worker.is_string()
            && last("worker", task).as_ref() != Some(&worker)
        {
            add(
                task,
                signed(json!({"at": now, "kind": "started", "worker": worker})),
            );
        }
        let was = last("to", task).unwrap_or_default();
        if was != task["state"] {
            // A state its worker's end gave is as old as that end, which says why too.
            let ended = entries(task).last().filter(|e| e["kind"] == "finished");
            let at = ended.map_or(json!(now), |e| e["at"].clone());
            let mut moved = json!({"at": at, "kind": "state", "from": was, "to": task["state"]});
            if ended.is_none() && task["reason"].is_string() {
                moved["text"] = json!(line(&task["reason"]));
            }
            add(task, signed(moved));
        }
    }
}

/// The questions the worker of the running `task` asked since it started, and their answers, from
/// the reports `ledger`.
pub(crate) fn heard(task: &mut Value, ledger: &Value) {
    if !is_item(task) {
        return;
    }
    let since = task["startedAt"].as_str().unwrap_or_default().to_owned();
    for q in ledger["questions"].as_array().into_iter().flatten() {
        if q["child"] != task["worker"] || q["at"].as_str().unwrap_or_default() < since.as_str() {
            continue;
        }
        let id = &q["id"];
        if !has(task, "question", "question", id) {
            let asked = json!({"at": q["at"], "kind": "question", "by": q["child"], "question": id,
                "text": line(&q["text"])});
            add(task, asked);
        }
        if q["answeredAt"].is_string() && !has(task, "answered", "question", id) {
            let by = q["answeredBy"].as_str().unwrap_or(PERSON);
            let answered = json!({"at": q["answeredAt"], "kind": "answered", "by": by,
                "question": id, "text": line(&q["answer"])});
            add(task, answered);
        }
    }
}

/// The worker of `task` ended at `at`: its outcome, and the first line of what it reported.
pub(crate) fn finished(task: &mut Value, at: &Value, outcome: &str, said: &Value) {
    let ended = json!({"at": at, "kind": "finished", "worker": task["worker"],
        "outcome": outcome, "text": line(said)});
    add(task, ended);
}

/// Whether something happened to `task` that the person has not seen and did not do.
pub(crate) fn unread(task: &Value) -> bool {
    let seen = task["seen"].as_u64().unwrap_or(0) as usize;
    entries(task).iter().skip(seen).any(|e| e["by"] != PERSON)
}

/// The activity of `task`, oldest first: news is kept as it is found, later than it happened.
pub(crate) fn oldest_first(task: &Value) -> Vec<Value> {
    let mut all = entries(task).to_vec();
    all.sort_by_key(|e| e["at"].as_str().unwrap_or_default().to_owned());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(task: &Value) -> Vec<&str> {
        let kinds = entries(task).iter().filter_map(|e| e["kind"].as_str());
        kinds.collect()
    }

    #[test]
    fn notes_each_change_once_and_only_on_an_item() {
        let mut item = json!({"id": "t-a", "state": "ready", "createdAt": "1"});
        begin(&mut item, &[json!({"number": 40})], "Pay button");
        assert_eq!(item["number"], 41);
        let plain = json!({"id": "t-b", "state": "running", "worker": "a1b2c3d4"});
        let mut tasks = [item, plain.clone()];
        let gates = [
            json!({"id": "g-a", "task": "t-a", "question": "Which?\nSay.", "at": "2",
            "recommend": "metres", "option": "feet", "resolvedAt": "3"}),
        ];
        tasks[0]["state"] = json!("running");
        tasks[0]["worker"] = json!("a1b2c3d4");
        for _ in 0..2 {
            note(&mut tasks, &gates, Some("home0001"), "4");
        }
        assert_eq!(
            kinds(&tasks[0]),
            ["added", "gate", "decided", "started", "state"]
        );
        let entries = entries(&tasks[0]);
        assert_eq!(
            (&entries[1]["text"], &entries[1]["recommend"]),
            (&json!("Which?"), &json!("metres"))
        );
        assert_eq!(
            entries[4],
            json!({"at": "4", "kind": "state", "from": "ready", "to": "running", "by": "home0001"})
        );
        assert_eq!(tasks[1], plain);
    }

    #[test]
    fn a_state_the_worker_gave_is_as_old_as_its_end() {
        let mut item = json!({"id": "t-a", "number": 1, "state": "running", "worker": "w", "startedAt": "2",
            "activity": [{"at": "1", "kind": "added", "by": "person", "to": "ready"}, {"at": "2", "kind": "started", "by": "person", "worker": "w"},
                {"at": "2", "kind": "state", "by": "person", "to": "running"}]});
        assert!(!unread(&item));
        let ledger = json!({"questions": [
            {"id": "q-0", "child": "w", "text": "of an earlier task", "at": "1"},
            {"id": "q-1", "child": "w", "text": "Metres?", "at": "3", "answer": "yes", "answeredAt": "4", "answeredBy": "home0001"},
            {"id": "q-2", "child": "other", "text": "Feet?", "at": "3"},
        ]});
        heard(&mut item, &ledger);
        heard(&mut item, &ledger);
        finished(
            &mut item,
            &json!("5"),
            "succeeded",
            &json!("Fixed it.\nAnd more."),
        );
        item["state"] = json!("succeeded");
        note(std::slice::from_mut(&mut item), &[], None, "9");
        assert_eq!(
            kinds(&item)[3..],
            ["question", "answered", "finished", "state"]
        );
        let all = entries(&item);
        assert_eq!(
            (&all[5]["text"], &all[6]["at"]),
            (&json!("Fixed it."), &json!("5"))
        );
        assert!(unread(&item));
        item["seen"] = json!(all.len());
        assert!(!unread(&item));
    }
}
