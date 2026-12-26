//! The goals of a bot on this Mac after the library changed them: how far the bot got, and its readings, stay.

use serde_json::{Value, json};

use crate::bots::goals::{self, state};
use crate::cli::output::Failure;
use crate::library::bots::improve::Kind;

/// What becomes of new goals: ones that would let a bot with nothing to work toward run wait, and ones
/// that would take its readings away are only offered.
pub fn kind(bot: &Value, was: Option<&Value>, now: Option<&Value>) -> Kind {
    let Ok(next) = merged(bot, was, now) else {
        return Kind::Kept;
    };
    if !goals::any(bot) && goals::any(&json!({"goals": next})) {
        return Kind::Waits;
    }
    let read = |goals: &[Value]| -> Vec<Value> {
        let all = goals.iter().flat_map(goals::milestones);
        let read = all.filter(|m| m["readings"].as_array().is_some_and(|r| !r.is_empty()));
        read.map(|m| m["id"].clone()).collect()
    };
    let kept = read(&next);
    let mine = bot["goals"].as_array().map_or(&[][..], Vec::as_slice);
    match read(mine).iter().all(|id| kept.contains(id)) {
        true => Kind::Itself,
        false => Kind::Kept,
    }
}

fn named<'a>(items: &'a [Value], item: &Value) -> Option<&'a Value> {
    items.iter().find(|i| i["text"] == item["text"])
}

/// The state an item has after the library went from `was` to `now`: how far the bot got stays, unless
/// it is where the library had it.
fn stands(mine: Option<&Value>, was: Option<&Value>, now: &Value) -> String {
    let kept = mine
        .filter(|mine| was.is_none_or(|was| state(was) == state(now) || state(was) != state(mine)));
    state(kept.unwrap_or(now)).to_owned()
}

/// The goals of `bot` as the library has them `now`, each one that it has already with its id and readings.
pub fn merged(
    bot: &Value,
    was: Option<&Value>,
    now: Option<&Value>,
) -> Result<Vec<Value>, Failure> {
    let list = |v: Option<&Value>| v.and_then(Value::as_array).cloned().unwrap_or_default();
    let (was, now) = (list(was), list(now));
    let mine = bot["goals"].as_array().cloned().unwrap_or_default();
    let mut all = mine.clone();
    let mut kept = Vec::new();
    for goal in &now {
        let (old, before) = (named(&mine, goal), named(&was, goal));
        let id = match old {
            Some(old) => old["id"].clone(),
            None => goals::add(
                &mut all,
                goal["text"].as_str().unwrap_or_default(),
                "active",
            )?["id"]
                .clone(),
        };
        let id = id.as_str().unwrap_or_default().to_owned();
        let mut milestones = Vec::new();
        for m in goals::milestones(goal) {
            let mine = old.and_then(|old| named(goals::milestones(old), m));
            let state = stands(mine, before.and_then(|b| named(goals::milestones(b), m)), m);
            let mut fields = vec![("state", state.as_str()), ("target", "")];
            for key in ["text", "measure", "target"] {
                fields.extend(m[key].as_str().map(|value| (key, value)));
            }
            milestones.push(match mine {
                Some(mine) => {
                    let mut next = mine.clone();
                    goals::put(&mut next, &fields)?;
                    next
                }
                None => goals::add_milestone(&mut all, &id, &fields)?,
            });
        }
        kept.push((id, stands(old, before, goal), milestones));
    }
    kept.into_iter()
        .map(|(id, state, milestones)| {
            let mut goal = goals::goal(&mut all, &id)?.clone();
            goal["state"] = json!(state);
            goal["milestones"] = json!(milestones);
            Ok(goal)
        })
        .collect()
}
