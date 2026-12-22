//! A bot's file as the parts that change one by one, and those of a bot on this Mac to compare them with.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::bots::bot_file::{self, only};
use crate::bots::goals;

/// Each part by its key: `purpose`, `goals`, `runs-on`, `lessons`, `skill:<name>`, `check-in:<preset>`,
/// `rule:<name>` for when a rule runs, `prompt:<name>` for what it asks, and `other:<field>` for what
/// this Mesa does not know.
pub type Parts = Map<String, Value>;

pub const RUNS_ON: &[&str] = &["agent", "model", "effort"];
const FILE: &[&str] = &[
    "kind", "version", "name", "purpose", "goals", "rules", "checkIns", "agent", "model", "effort",
    "skills", "lessons",
];
const GOAL: &[&str] = &["text", "state", "milestones"];
const MILESTONE: &[&str] = &["text", "measure", "target", "state"];

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// The keys of a rule that say when it runs.
pub fn trigger_keys() -> Vec<&'static str> {
    let mut keys = bot_file::rule_keys();
    keys.retain(|key| !["name", "prompt"].contains(key));
    keys
}

/// Each field of `item` that is none of `known`, added to `found` under `place` with whose it is.
fn others(found: &mut Parts, (place, item): (&str, &Value), whose: &Value, known: &[&str]) {
    let fields = item.as_object().into_iter().flatten();
    for (key, value) in fields.filter(|(key, _)| !known.contains(&key.as_str())) {
        let at = found.entry(format!("other:{place}{key}"));
        let all = at.or_insert_with(|| json!([]));
        if let Some(all) = all.as_array_mut() {
            all.push(json!([whose, value]));
        }
    }
}

fn goal(goal: &Value) -> Value {
    let kept = |item: &Value, keys: &[&str]| {
        let mut kept = only(item, keys);
        if kept.get("state").is_none() {
            kept["state"] = json!("active");
        }
        kept
    };
    let milestones: Vec<Value> = goals::milestones(goal)
        .iter()
        .map(|m| kept(m, MILESTONE))
        .collect();
    let mut goal = kept(goal, &["text", "state"]);
    goal["milestones"] = json!(milestones);
    goal
}

/// The parts of a file whose content was checked.
pub fn of(file: &Value) -> Parts {
    let mut parts = Parts::new();
    parts.insert(
        "purpose".into(),
        json!(file["purpose"].as_str().unwrap_or_default().trim()),
    );
    let goals: Vec<Value> = items(&file["goals"]).map(goal).collect();
    parts.insert("goals".into(), json!(goals));
    parts.insert("runs-on".into(), only(file, RUNS_ON));
    for skill in items(&file["skills"]).filter_map(Value::as_str) {
        parts.insert(format!("skill:{skill}"), json!(true));
    }
    for (preset, cron) in file["checkIns"].as_object().into_iter().flatten() {
        parts.insert(format!("check-in:{preset}"), cron.clone());
    }
    let keys = trigger_keys();
    for rule in items(&file["rules"]) {
        let name = rule["name"].as_str().unwrap_or_default();
        parts.insert(format!("rule:{name}"), only(rule, &keys));
        parts.insert(format!("prompt:{name}"), rule["prompt"].clone());
    }
    let lessons: Vec<&Value> = items(&file["lessons"]).collect();
    parts.insert("lessons".into(), json!(lessons));

    others(&mut parts, ("", file), &Value::Null, FILE);
    for rule in items(&file["rules"]) {
        others(
            &mut parts,
            ("rules.", rule),
            &rule["name"],
            &bot_file::rule_keys(),
        );
    }
    for goal in items(&file["goals"]) {
        others(&mut parts, ("goals.", goal), &goal["text"], GOAL);
        for milestone in goals::milestones(goal) {
            others(
                &mut parts,
                ("milestones.", milestone),
                &milestone["text"],
                MILESTONE,
            );
        }
    }
    parts
}

/// The file the record `bot` would be, its `rules` under the names `named` gives them in the library's file, and
/// no lesson.
pub fn file_of(
    bot: &Value,
    purpose: &str,
    rules: &[Value],
    named: &BTreeMap<String, String>,
) -> Value {
    let mut rules = rules.to_vec();
    for rule in &mut rules {
        let local = rule["name"].as_str().unwrap_or_default();
        if let Some((theirs, _)) = named.iter().find(|(_, here)| *here == local) {
            rule["name"] = json!(theirs);
        }
    }
    bot_file::of(bot, purpose, &rules, &[])
}

/// `goals` without how far each is, which changes as the bot works.
pub fn stateless(goals: &Value) -> Value {
    let drop = |item: &Value| {
        let mut item = item.clone();
        if let Some(item) = item.as_object_mut() {
            item.shift_remove("state");
        }
        item
    };
    let one = |goal: &Value| {
        let mut out = drop(goal);
        out["milestones"] = goals::milestones(goal).iter().map(drop).collect();
        out
    };
    items(goals).map(one).collect()
}

/// `part` as `from` has it put in `file`, or taken out of it; every other field stays, also one Mesa does not know.
pub fn put(file: &mut Value, part: &str, from: &Parts) {
    let value = from.get(part);
    let (kind, name) = part.split_once(':').unwrap_or((part, ""));
    let set =
        |item: &mut Value, key: &str, value: Option<&Value>| match (value, item.as_object_mut()) {
            (Some(value), _) => item[key] = value.clone(),
            (None, Some(item)) => drop(item.shift_remove(key)),
            _ => {}
        };
    let list = |file: &mut Value, key: &str| -> Vec<Value> {
        file[key].as_array().cloned().unwrap_or_default()
    };
    match kind {
        "purpose" | "goals" | "lessons" => set(file, kind, value),
        "runs-on" => {
            for key in RUNS_ON {
                set(file, key, value.and_then(|v| v.get(*key)));
            }
        }
        "skill" => {
            let mut skills = list(file, "skills");
            skills.retain(|s| s != name);
            skills.extend(value.map(|_| json!(name)));
            file["skills"] = json!(skills);
        }
        "check-in" => {
            if !file["checkIns"].is_object() {
                file["checkIns"] = json!({});
            }
            set(&mut file["checkIns"], name, value);
        }
        "rule" | "prompt" => {
            let mut rules = list(file, "rules");
            let at = rules.iter().position(|r| r["name"] == name);
            match (at, value) {
                (Some(at), Some(value)) if kind == "prompt" => rules[at]["prompt"] = value.clone(),
                (Some(at), Some(value)) => {
                    for key in trigger_keys() {
                        set(&mut rules[at], key, value.get(key));
                    }
                }
                (Some(at), None) => drop(rules.remove(at)),
                (None, Some(value)) => {
                    let mut rule = json!({"name": name});
                    for key in trigger_keys() {
                        set(&mut rule, key, value.get(key));
                    }
                    set(&mut rule, "prompt", from.get(&format!("prompt:{name}")));
                    rules.push(rule);
                }
                (None, None) => {}
            }
            file["rules"] = json!(rules);
        }
        _ => {}
    }
}
