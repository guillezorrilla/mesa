//! The bot a proposal of a new one makes, what is held of it since, and how an undo takes it away.

use serde_json::{Map, Value, json};

use crate::automations::rules;
use crate::bots::crew::Crew;
use crate::bots::proposals::kinds::name_of;
use crate::bots::record::create::{self, New};
use crate::bots::record::remove;
use crate::bots::{goals, note, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The bot made from the proposed `value`, as `value` says it: null for none.
pub(super) fn held(call: &Call, value: &Value) -> Result<Value, Failure> {
    let bots = store::list(call)?;
    let Some(made) = store::by_id(&bots, &value["id"]) else {
        return Ok(Value::Null);
    };
    let config = crate::profile::config::opened(call)?;
    let keys = value.as_object().into_iter().flatten();
    let mut now = Map::new();
    for (key, _) in keys {
        let held = match key.as_str() {
            "purpose" => json!(note::text::purpose(&note::body(&config, name_of(made))?)),
            "goal" => match made["goals"].as_array().map(Vec::as_slice) {
                Some([only]) if goals::milestones(only).is_empty() => only["text"].clone(),
                _ => Value::Null,
            },
            key => made.get(key).cloned().unwrap_or_default(),
        };
        now.insert(key.clone(), held);
    }
    Ok(Value::Object(now))
}

/// The bot `value` made, with its id; null takes the bot `was` away, unless it has work of its own.
pub(super) fn put(call: &Call, was: &Value, value: &Value) -> Result<Value, Failure> {
    if value.is_null() {
        let name = was["name"].as_str().unwrap_or_default();
        if !Crew::load(call)?.live(name).is_empty() {
            let message = format!(
                "{name} has sessions that have not ended: take it away with mesa bots remove {name} --stop if you mean it"
            );
            return Err(Failure::usage(message));
        }
        // What came after it would go with it.
        let bot = store::get(call, name)?;
        let goals = bot["goals"].as_array().map_or(0, Vec::len);
        let own = usize::from(was.get("goal").is_some());
        if goals > own || !rules::of_bot(call, name)?.is_empty() {
            let message = format!(
                "{name} has goals or rules of its own now: take it away with mesa bots remove {name} if you mean it"
            );
            return Err(Failure::usage(message));
        }
        remove::removed(call, &bot, false)?;
        return Ok(Value::Null);
    }
    let text = |key: &str| value[key].as_str();
    let others = value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, v)| {
            let own = ["name", "goal", "purpose", "id"].contains(&key.as_str());
            Some((key.as_str(), v.as_str().filter(|_| !own)?))
        });
    let new = New {
        name: text("name"),
        goal: text("goal"),
        purpose: text("purpose"),
        fields: others.collect(),
    };
    let config = crate::profile::config::opened(call)?;
    let (bot, _, _) = create::made(call, &config, &new, |_, _| {})?;
    let mut held = value.clone();
    held["id"] = bot["id"].clone();
    Ok(held)
}
