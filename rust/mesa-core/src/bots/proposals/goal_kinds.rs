//! The change a proposal of a goal or of its milestones makes in a bot's goals.

use serde_json::{Value, json};

use crate::bots::bot_file::only;
use crate::bots::goals;
use crate::bots::proposals::kinds::{GOAL, MILESTONE};
use crate::cli::output::Failure;

/// The text fields of `item`, all that `keys` name: an empty one for what it lacks.
fn texts<'a>(item: &'a Value, keys: &[&'static str]) -> Vec<(&'static str, &'a str)> {
    let keys = keys.iter().filter(|key| **key != "id");
    keys.map(|key| (*key, item[*key].as_str().unwrap_or_default()))
        .collect()
}

pub(super) fn put_goal(
    goals: &mut Vec<Value>,
    was: &Value,
    value: &Value,
) -> Result<Value, Failure> {
    let id = was["id"].as_str().unwrap_or_default();
    if value.is_null() {
        if !goals::milestones(goals::goal(goals, id)?).is_empty() {
            let message = format!(
                "goal {id} has milestones now: take it away with mesa bots goals remove if you mean it"
            );
            return Err(Failure::usage(message));
        }
        goals::remove(goals, id);
        return Ok(Value::Null);
    }
    if was.is_null() {
        let text = value["text"].as_str().unwrap_or_default();
        let added = goals::add(goals, text, "active")?;
        return Ok(only(&added, GOAL));
    }
    let goal = goals::goal(goals, id)?;
    goals::put(goal, &texts(value, GOAL))?;
    Ok(only(goal, GOAL))
}

pub(super) fn put_milestones(
    goals: &mut Vec<Value>,
    was: &Value,
    value: &Value,
) -> Result<Value, Failure> {
    let of = value["goal"].as_str().unwrap_or_default();
    let listed = |side: &Value| side["milestones"].as_array().cloned().unwrap_or_default();
    let (before, after) = (listed(was), listed(value));
    for gone in before
        .iter()
        .filter(|b| !after.iter().any(|a| a["id"] == b["id"]))
    {
        let id = gone["id"].as_str().unwrap_or_default();
        let readings = &goals::milestone(goals, id)?["readings"];
        if readings.as_array().is_some_and(|r| !r.is_empty()) {
            let message = format!(
                "milestone {id} has readings now: take it away with mesa bots milestones remove if you mean it"
            );
            return Err(Failure::usage(message));
        }
        goals::remove(goals, id);
    }
    let mut now = Vec::new();
    for milestone in &after {
        let fields = texts(milestone, MILESTONE);
        let held = match milestone["id"].as_str() {
            Some(id) => {
                let held = goals::milestone(goals, id)?;
                goals::put(held, &fields)?;
                held.clone()
            }
            None => goals::add_milestone(goals, of, &fields)?,
        };
        now.push(only(&held, MILESTONE));
    }
    Ok(json!({"goal": of, "milestones": now}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestones_are_added_changed_and_taken_back() {
        let mut goals = Vec::new();
        let none = put_goal(&mut goals, &Value::Null, &json!({"text": "Steady"})).unwrap();
        assert_eq!(
            none,
            json!({"id": "g1", "text": "Steady", "state": "active"})
        );
        let was = json!({"goal": "g1", "milestones": []});
        let new = json!({"text": "No flaky", "measure": "flaky a week", "target": "0", "state": "active"});
        let held = put_milestones(
            &mut goals,
            &was,
            &json!({"goal": "g1", "milestones": [new]}),
        )
        .unwrap();
        assert_eq!(held["milestones"][0]["id"], "m1");
        assert!(put_goal(&mut goals, &none, &Value::Null).is_err());

        let mut paused = held.clone();
        paused["milestones"][0]["state"] = json!("paused");
        if let Some(milestone) = paused["milestones"][0].as_object_mut() {
            milestone.shift_remove("target");
        }
        assert_eq!(put_milestones(&mut goals, &held, &paused).unwrap(), paused);
        assert_eq!(put_milestones(&mut goals, &paused, &held).unwrap(), held);

        goals::read(&mut goals, "m1", "4", None).unwrap();
        assert!(put_milestones(&mut goals, &held, &was).is_err());
        goals[0]["milestones"][0]["readings"] = json!([]);
        assert_eq!(put_milestones(&mut goals, &held, &was).unwrap(), was);
        assert_eq!(
            put_goal(&mut goals, &none, &Value::Null).unwrap(),
            Value::Null
        );
        assert!(goals.is_empty());
    }
}
