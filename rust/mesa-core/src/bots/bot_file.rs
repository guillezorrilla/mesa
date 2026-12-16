//! The file a bot travels in, `mesa bots export`'s and `mesa bots import`'s: what it is and what it
//! works toward, and nothing of what it has seen or of the profile it ran in.

use serde_json::{Value, json};

use crate::automations::rules::{self, TRIGGERS};
use crate::bots::{goals, proactive};
use crate::cli::output::Failure;
use crate::shared::untrusted::typeable;

const KIND: &str = "mesa-bot";
/// The version this Mesa writes, and the newest it reads.
const VERSION: u64 = 1;

fn usage(message: impl Into<String>) -> Failure {
    Failure::new("usage", message)
}

/// `keys` of `item`, those it has.
pub(crate) fn only(item: &Value, keys: &[&str]) -> Value {
    let kept = keys
        .iter()
        .filter_map(|key| Some(((*key).to_owned(), item.get(*key)?.clone())));
    Value::Object(kept.collect())
}

/// What the file says of a rule: its name, its trigger and its prompt.
pub(crate) fn rule_keys() -> Vec<&'static str> {
    let triggers = TRIGGERS
        .iter()
        .flat_map(|trigger| trigger.1.iter().copied());
    ["name", "when"]
        .into_iter()
        .chain(triggers)
        .chain(["prompt"])
        .collect()
}

/// What the file says of one rule, `given`, as a rule that asks `bot`.
pub(crate) fn rule(bot: &Value, given: &Value) -> Value {
    let mut rule = proactive::rule(bot, "", &Value::Null);
    if let (Some(rule), Value::Object(given)) = (rule.as_object_mut(), only(given, &rule_keys())) {
        for key in ["name", "when", "cron", "preset"] {
            rule.shift_remove(key);
        }
        rule.extend(given);
    }
    rule
}

/// The file of the record `bot` with its `purpose`, its `rules` and the `lessons` the person gives.
pub(crate) fn of(bot: &Value, purpose: &str, rules: &[Value], lessons: &[String]) -> Value {
    let goals = bot["goals"].as_array().into_iter().flatten().map(|goal| {
        let milestones = goals::milestones(goal).iter();
        let milestones: Vec<Value> = milestones
            .map(|m| only(m, &["text", "measure", "target", "state"]))
            .collect();
        let mut goal = only(goal, &["text", "state"]);
        goal["milestones"] = json!(milestones);
        goal
    });
    let (presets, own): (Vec<&Value>, Vec<&Value>) =
        rules.iter().partition(|rule| rule.get("preset").is_some());
    let keys = rule_keys();
    let own: Vec<Value> = own.into_iter().map(|rule| only(rule, &keys)).collect();
    let checkins = presets
        .into_iter()
        .filter_map(|rule| Some((rule["preset"].as_str()?.to_owned(), rule["cron"].clone())));
    let mut file = json!({
        "kind": KIND,
        "version": VERSION,
        "name": bot["name"],
        "purpose": purpose,
        "goals": goals.collect::<Vec<_>>(),
        "rules": own,
        "checkIns": Value::Object(checkins.collect()),
        "agent": bot["agent"],
    });
    for key in ["model", "effort"] {
        if let Some(value) = bot.get(key) {
            file[key] = value.clone();
        }
    }
    file["skills"] = bot.get("skills").cloned().unwrap_or(json!([]));
    file["lessons"] = json!(lessons);
    file
}

/// Every text in `value` as `f` makes it.
pub(crate) fn texts(value: &Value, f: &impl Fn(&str) -> String) -> Value {
    match value {
        Value::String(text) => json!(f(text)),
        Value::Array(items) => items.iter().map(|item| texts(item, f)).collect(),
        Value::Object(map) => {
            let map = map.iter().map(|(key, v)| (f(key), texts(v, f)));
            Value::Object(map.collect())
        }
        other => other.clone(),
    }
}

/// A bot's file read: its texts with no character a terminal would act on or hide.
pub(crate) fn read(text: &str) -> Result<Value, Failure> {
    let file: Value = serde_json::from_str(text).unwrap_or_default();
    if file["kind"] != KIND {
        return Err(usage("this is not a file of mesa bots export"));
    }
    match file["version"].as_u64() {
        Some(1..=VERSION) => Ok(texts(&file, &typeable)),
        Some(0) | None => Err(usage("this file of mesa bots export has no version")),
        Some(_) => Err(usage(
            "a newer Mesa made this file: update Mesa, then import it",
        )),
    }
}

/// The lines of `text` as lessons, each a fact of a memory.
pub(crate) fn lessons(text: &str) -> Result<Vec<String>, Failure> {
    text.lines()
        .map(|line| line.trim().trim_start_matches("- "))
        .filter(|line| !line.is_empty())
        .map(|line| goals::line("a lesson", line))
        .collect()
}

/// The file's goals with ids of their own and no reading.
pub(crate) fn goals(file: &Value) -> Result<Vec<Value>, Failure> {
    let mut made = Vec::new();
    let state = |item: &Value| item["state"].as_str().unwrap_or("active").to_owned();
    for goal in file["goals"].as_array().into_iter().flatten() {
        let text = goal["text"].as_str().unwrap_or_default();
        let added = goals::add(&mut made, text, "active")?;
        let id = added["id"].as_str().unwrap_or_default();
        for milestone in goals::milestones(goal) {
            let state = state(milestone);
            let mut fields = vec![("state", state.as_str())];
            for key in ["text", "measure", "target"] {
                fields.extend(milestone[key].as_str().map(|value| (key, value)));
            }
            goals::add_milestone(&mut made, id, &fields)?;
        }
        goals::put(goals::goal(&mut made, id)?, &[("state", &state(goal))])?;
    }
    Ok(made)
}

/// The check-in choices of `file`: each preset with its cron, and the names this Mesa has none for.
pub(crate) fn checkins(file: &Value) -> (Vec<(&str, &Value)>, Vec<&str>) {
    let all = file["checkIns"].as_object().into_iter().flatten();
    let (known, unknown): (Vec<_>, Vec<_>) = all
        .map(|(preset, cron)| (preset.as_str(), cron))
        .partition(|(preset, _)| rules::PRESETS.contains(preset));
    let unknown = unknown.into_iter().map(|(preset, _)| preset);
    (known, unknown.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_travels_and_drops_the_rest() {
        let bot = json!({"id": "1", "name": "scout", "agent": "claude", "model": "opus",
            "permissionMode": "trust", "project": "lantern-cove", "skills": ["pr"],
            "goals": [{"id": "g4", "text": "Keep", "state": "paused", "milestones": [
                {"id": "m7", "text": "None", "measure": "wrong", "target": "0", "state": "done",
                 "readings": [{"at": "2026-01-01T00:00:00.000Z", "value": "3"}]}]}]});
        let rules = [
            json!({"name": "tides", "project": "lantern-cove", "enabled": true, "when": "cron",
                "cron": "0 8 * * *", "run": "ask", "bot": "scout", "prompt": "Read", "guardrail": "allow"}),
            json!({"name": "scout daily", "preset": "daily", "cron": "0 9 * * *"}),
        ];
        let file = of(&bot, "Watch", &rules, &["Feet, not metres".to_owned()]);
        assert_eq!(
            file,
            json!({"kind": KIND, "version": 1, "name": "scout", "purpose": "Watch",
                "goals": [{"text": "Keep", "state": "paused", "milestones": [
                    {"text": "None", "measure": "wrong", "target": "0", "state": "done"}]}],
                "rules": [{"name": "tides", "when": "cron", "cron": "0 8 * * *", "prompt": "Read"}],
                "checkIns": {"daily": "0 9 * * *"}, "agent": "claude", "model": "opus",
                "skills": ["pr"], "lessons": ["Feet, not metres"]})
        );
        let goals = goals(&file).unwrap();
        assert_eq!(
            (&goals[0]["id"], &goals[0]["state"]),
            (&json!("g1"), &json!("paused"))
        );
        assert_eq!(goals[0]["milestones"][0]["readings"], json!([]));
        assert_eq!(goals[0]["milestones"][0]["state"], "done");
        assert_eq!(read(&file.to_string()).unwrap(), file);
    }

    #[test]
    fn refuses_what_it_cannot_read_and_hides_nothing() {
        for (text, why) in [
            ("{", "not a file"),
            (r#"{"kind": "other", "version": 1}"#, "not a file"),
            (r#"{"kind": "mesa-bot", "version": 2}"#, "newer Mesa"),
            (r#"{"kind": "mesa-bot"}"#, "no version"),
        ] {
            assert!(read(text).unwrap_err().message.contains(why), "{text}");
        }
        let sly = json!({"kind": KIND, "version": 1, "purpose": "a\x1b[2Kb"});
        let file = read(&sly.to_string()).unwrap();
        assert!(!file["purpose"].as_str().unwrap().contains('\x1b'));
    }
}
