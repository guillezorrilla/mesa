//! A bot's standing goals and their milestones, kept on its record in bots.yaml: what its
//! Heartbeat and check-ins work toward, and each change of them (bots/goals/command.rs and
//! bots/proposals/ make them).

pub mod command;
pub mod proactive;
pub mod prompts;
pub mod wake;

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::shared::formats::schema::*;

pub(crate) const STATES: &[&str] = &["active", "paused", "done"];
const LINE_CHARS: usize = 500;
/// How many readings a milestone keeps, its newest.
const READINGS: usize = 500;

pub(crate) fn schema() -> S {
    let line = || filled(LINE_CHARS);
    let reading = obj(vec![("at", Time), ("value", line()), ("note", opt(line()))]);
    let milestone = obj(vec![
        ("id", line()),
        ("text", line()),
        ("state", Enum(STATES)),
        ("measure", line()),
        ("target", opt(line())),
        ("readings", def(list(reading), Value::Array(Vec::new()))),
    ]);
    list(obj(vec![
        ("id", line()),
        ("text", line()),
        ("state", Enum(STATES)),
        ("createdAt", opt(Time)),
        ("milestones", def(list(milestone), Value::Array(Vec::new()))),
    ]))
}

/// The active ones of `items`, goals or milestones.
fn active(items: &Value) -> impl Iterator<Item = &Value> {
    let items = items.as_array().into_iter().flatten();
    items.filter(|item| item["state"] == "active")
}

/// Whether `bot` has a goal to work toward.
pub(crate) fn any(bot: &Value) -> bool {
    active(&bot["goals"]).next().is_some()
}

/// Refuses to wake a `bot` that has nothing to work toward.
pub(crate) fn needed(bot: &Value) -> Result<(), Failure> {
    if any(bot) {
        return Ok(());
    }
    let name = bot["name"].as_str().unwrap_or_default();
    let message = format!(
        "{name} has no active goal to work toward: give it one first (mesa bots goals add {name} \"<goal>\")"
    );
    Err(Failure::usage(message))
}

/// `text` as the one line `what` is kept as.
pub(crate) fn line(what: &str, text: &str) -> Result<String, Failure> {
    let text = crate::shared::text::one_line::one_line(text);
    let chars = text.chars().count();
    if text.is_empty() {
        return Err(Failure::usage(format!("{what} is empty")));
    }
    if chars > LINE_CHARS {
        let message = format!("{what} has at most {LINE_CHARS} characters, not {chars}");
        return Err(Failure::usage(message));
    }
    Ok(text)
}

/// `change` made to the goals of `bot`.
pub(crate) fn change<T>(
    bot: &mut Value,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, Failure>,
) -> Result<T, Failure> {
    let mut goals = bot["goals"].as_array().cloned().unwrap_or_default();
    let out = change(&mut goals)?;
    bot["goals"] = json!(goals);
    Ok(out)
}

/// How far a goal or a milestone is; one that does not say is active.
pub(crate) fn state(item: &Value) -> &str {
    item["state"].as_str().unwrap_or("active")
}

/// The milestones of `goal`.
pub(crate) fn milestones(goal: &Value) -> &[Value] {
    goal["milestones"].as_array().map_or(&[], Vec::as_slice)
}

/// The next free id after `ids`: `letter` and a number.
fn next_id<'a>(letter: char, ids: impl Iterator<Item = &'a Value>) -> String {
    let numbers = ids.filter_map(|item| item["id"].as_str()?.strip_prefix(letter)?.parse().ok());
    format!("{letter}{}", numbers.max().unwrap_or(0_u64) + 1)
}

/// The goal `id` of `goals`.
pub(crate) fn goal<'a>(goals: &'a mut [Value], id: &str) -> Result<&'a mut Value, Failure> {
    let found = goals.iter_mut().find(|g| g["id"] == id);
    found.ok_or_else(|| Failure::new("not_found", format!("no goal {id}; see mesa bots goals")))
}

/// The milestone `id` of any of `goals`.
pub(crate) fn milestone<'a>(goals: &'a mut [Value], id: &str) -> Result<&'a mut Value, Failure> {
    let all = goals
        .iter_mut()
        .filter_map(|g| g["milestones"].as_array_mut());
    let found = all.flatten().find(|m| m["id"] == id);
    let missing = || format!("no milestone {id}; see mesa bots goals");
    found.ok_or_else(|| Failure::new("not_found", missing()))
}

/// A new goal of `goals`.
pub(crate) fn add(goals: &mut Vec<Value>, text: &str, state: &str) -> Result<Value, Failure> {
    let goal = json!({
        "id": next_id('g', goals.iter()),
        "text": line("a goal", text)?,
        "state": state,
        "createdAt": crate::shared::state::now_iso(),
        "milestones": [],
    });
    goals.push(goal.clone());
    Ok(goal)
}

/// `fields` (`text`, `measure`, `target`, `state`) put in a goal or a milestone; an empty target
/// takes it away.
pub(crate) fn put(item: &mut Value, fields: &[(&str, &str)]) -> Result<(), Failure> {
    for (key, value) in fields {
        if *key == "target" && js_trim(value).is_empty() {
            if let Some(item) = item.as_object_mut() {
                item.shift_remove("target");
            }
            continue;
        }
        if *key == "state" && !STATES.contains(value) {
            return Err(Failure::usage(format!(
                "a state is {}, not {value}",
                STATES.join(", ")
            )));
        }
        item[*key] = json!(line(&format!("its {key}"), value)?);
    }
    Ok(())
}

/// A new milestone of the goal `of`: its `fields` as `put` takes them, with the measure it needs.
pub(crate) fn add_milestone(
    goals: &mut [Value],
    of: &str,
    fields: &[(&str, &str)],
) -> Result<Value, Failure> {
    let id = next_id('m', goals.iter().flat_map(milestones));
    let goal = goal(goals, of)?;
    let mut new = json!({"id": id, "text": "", "state": "active", "measure": ""});
    put(&mut new, fields)?;
    for key in ["text", "measure"] {
        line(
            &format!("a milestone's {key}"),
            new[key].as_str().unwrap_or_default(),
        )?;
    }
    new["readings"] = json!([]);
    if let Some(milestones) = goal["milestones"].as_array_mut() {
        milestones.push(new.clone());
    }
    Ok(new)
}

/// The goal or milestone `id` taken out of `goals`.
pub(crate) fn remove(goals: &mut Vec<Value>, id: &str) -> Option<Value> {
    if let Some(at) = goals.iter().position(|g| g["id"] == id) {
        return Some(goals.remove(at));
    }
    goals.iter_mut().find_map(|goal| {
        let milestones = goal["milestones"].as_array_mut()?;
        let at = milestones.iter().position(|m| m["id"] == id)?;
        Some(milestones.remove(at))
    })
}

/// A reading of the milestone `id`, taken now; the oldest past `READINGS` are dropped.
pub(crate) fn read(
    goals: &mut [Value],
    id: &str,
    value: &str,
    note: Option<&str>,
) -> Result<Value, Failure> {
    let milestone = milestone(goals, id)?;
    let mut reading = json!({
        "at": crate::shared::state::now_iso(),
        "value": line("a reading", value)?,
    });
    if let Some(note) = note {
        reading["note"] = json!(line("its note", note)?);
    }
    if let Some(readings) = milestone["readings"].as_array_mut() {
        readings.push(reading.clone());
        readings.drain(..readings.len().saturating_sub(READINGS));
    }
    Ok(reading)
}

/// The active goals of `bot` as the lines of a prompt, each with its id and its active milestones,
/// their id, measure, target and latest reading.
pub(crate) fn lines(bot: &Value) -> String {
    let text = |item: &Value, key: &str| item[key].as_str().unwrap_or_default().to_owned();
    let mut lines = Vec::new();
    for goal in active(&bot["goals"]) {
        lines.push(format!("- {} {}", text(goal, "id"), text(goal, "text")));
        for milestone in active(&goal["milestones"]) {
            let mut line = format!(
                "  - {} {}: {}",
                text(milestone, "id"),
                text(milestone, "text"),
                text(milestone, "measure")
            );
            if let Some(target) = milestone["target"].as_str() {
                line.push_str(&format!(", target {target}"));
            }
            let readings = milestone["readings"].as_array();
            if let Some(last) = readings.and_then(|readings| readings.last()) {
                let day: String = text(last, "at").chars().take(10).collect();
                line.push_str(&format!(", was {} on {day}", text(last, "value")));
            }
            lines.push(line);
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_active_goals_with_their_latest_readings() {
        let milestone = |text: &str, state: &str| {
            json!({"id": text, "text": text, "state": state, "measure": "wrong heights", "target": "0",
                "readings": [{"at": "2026-01-01T09:00:00.000Z", "value": "7"}, {"at": "2026-01-02T09:00:00.000Z", "value": "4"}]})
        };
        let bot = json!({"goals": [
            {"id": "a", "text": "Keep the tables right", "state": "active",
                "milestones": [milestone("None wrong", "active"), milestone("Old", "done")]},
            {"id": "b", "text": "Rest", "state": "paused", "milestones": []},
        ]});
        assert!(any(&bot) && !any(&json!({"goals": [{"state": "done"}]})) && !any(&json!({})));
        assert_eq!(
            lines(&bot),
            "- a Keep the tables right\n  - None wrong None wrong: wrong heights, target 0, was 4 on 2026-01-02"
        );
    }

    #[test]
    fn keeps_the_newest_readings_and_gives_each_item_its_own_id() {
        let mut goals = Vec::new();
        add(&mut goals, " Keep the\ntables right ", "active").unwrap();
        assert_eq!(goals[0]["text"], "Keep the tables right");
        let fields = [("text", "None wrong"), ("measure", "wrong heights")];
        add_milestone(&mut goals, "g1", &fields).unwrap();
        add(&mut goals, "Rest", "active").unwrap();
        assert_eq!(
            add_milestone(&mut goals, "g2", &fields).unwrap()["id"],
            "m2"
        );
        assert!(add_milestone(&mut goals, "g2", &fields[..1]).is_err());
        assert!(add_milestone(&mut goals, "g9", &fields).is_err());
        for n in 0..READINGS + 2 {
            read(&mut goals, "m1", &n.to_string(), None).unwrap();
        }
        let readings = goals[0]["milestones"][0]["readings"].as_array().unwrap();
        assert_eq!(
            (readings.len(), &readings[0]["value"]),
            (READINGS, &json!("2"))
        );
        assert!(read(&mut goals, "m1", " ", None).is_err());
        assert_eq!(remove(&mut goals, "m2").unwrap()["id"], "m2");
        assert!(remove(&mut goals, "m2").is_none());
    }
}
