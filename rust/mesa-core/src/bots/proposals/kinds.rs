//! The kinds of proposal: what the record holds where one goes (`held`) and the change itself (`put`),
//! which an undo makes the other way round.

use serde_json::{Value, json};

use crate::automations::rules;
use crate::bots::bot_file::only;
use crate::bots::goals::proactive;
use crate::bots::proposals::goal_kinds::{put_goal, put_milestones};
use crate::bots::proposals::new_bot;
use crate::bots::record::set;
use crate::bots::{goals, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(crate) const KINDS: &[&str] = &[
    "goal",
    "milestones",
    "check-ins",
    "heartbeat",
    "model",
    "permission-mode",
    "skills",
    "rule",
    "rename",
    "new-bot",
];
/// What a goal and a milestone are, their milestones and readings aside.
pub(crate) const GOAL: &[&str] = &["id", "text", "state"];
pub(crate) const MILESTONE: &[&str] = &["id", "text", "measure", "target", "state"];

/// The fields of `mesa bots set` a `kind` changes, the first the one its word is for.
pub(crate) fn fields_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "model" => &["model", "effort"],
        "permission-mode" => &["permissionMode"],
        "skills" => &["skills"],
        "rename" => &["name"],
        _ => &[],
    }
}

pub(crate) fn name_of(bot: &Value) -> &str {
    bot["name"].as_str().unwrap_or_default()
}

/// What `bot` holds now where `value`, one of a proposal of `kind`, goes: null for nothing.
pub(crate) fn held(call: &Call, bot: &Value, kind: &str, value: &Value) -> Result<Value, Failure> {
    let find = |items: &Value, id: &Value| {
        let items = items.as_array().into_iter().flatten();
        items
            .filter(|_| id.is_string())
            .find(|i| i["id"] == *id)
            .cloned()
    };
    Ok(match kind {
        "goal" => find(&bot["goals"], &value["id"]).map_or(Value::Null, |goal| only(&goal, GOAL)),
        "milestones" => {
            let Some(goal) = find(&bot["goals"], &value["goal"]) else {
                return Ok(Value::Null);
            };
            let asked = value["milestones"].as_array().into_iter().flatten();
            let now: Vec<Value> = asked
                .filter_map(|m| find(&goal["milestones"], &m["id"]))
                .map(|m| only(&m, MILESTONE))
                .collect();
            json!({"goal": value["goal"], "milestones": now})
        }
        "check-ins" | "heartbeat" => {
            let presets = value.as_object().into_iter().flatten();
            let presets = presets.map(|(preset, _)| preset.as_str());
            Value::Object(proactive::choices(call, bot, presets)?)
        }
        "rule" => {
            let mut own = rules::of_bot(call, name_of(bot))?;
            let at = rules::position(&own, value["name"].as_str().unwrap_or_default());
            at.map_or(Value::Null, |at| own.swap_remove(at))
        }
        "new-bot" => new_bot::held(call, value)?,
        _ => {
            let keys = value.as_object().into_iter().flatten();
            let now = keys.map(|(key, _)| (key.clone(), bot.get(key).cloned().unwrap_or_default()));
            Value::Object(now.collect())
        }
    })
}

/// `value` put in `bot` in the place of `was`, which it holds now; null takes `was` away. The value
/// as it is held then, with the ids it was given. For a caller that holds the bot's Home.
pub(crate) fn put(
    call: &Call,
    bot: &Value,
    kind: &str,
    was: &Value,
    value: &Value,
) -> Result<Value, Failure> {
    let on_record = |change: &dyn Fn(&mut Vec<Value>) -> Result<Value, Failure>| {
        store::update(call, |bots| {
            let name = name_of(bot);
            let at = store::position(bots, name).ok_or_else(|| store::unknown(name))?;
            goals::change(&mut bots[at], change)
        })
    };
    match kind {
        "goal" => on_record(&|goals| put_goal(goals, was, value)),
        "milestones" => on_record(&|goals| put_milestones(goals, was, value)),
        "check-ins" | "heartbeat" => {
            let choices = value.as_object().cloned().unwrap_or_default();
            proactive::put(call, bot, &choices)?;
            Ok(value.clone())
        }
        "rule" => {
            rules::replaced(call, was, value)?;
            Ok(value.clone())
        }
        "new-bot" => new_bot::put(call, was, value),
        _ => {
            let words: Vec<(&str, String)> = value
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, value)| (key.as_str(), as_word(value)))
                .collect();
            let pairs: Vec<(&str, &str)> = words.iter().map(|(k, v)| (*k, v.as_str())).collect();
            // The person has agreed to what it widens.
            set::changed_to(call, name_of(bot), &pairs, true)?;
            Ok(value.clone())
        }
    }
}

/// A field's value as `mesa bots set` takes it: empty for none.
pub(super) fn as_word(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            let items: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            items.join(",")
        }
        _ => String::new(),
    }
}
