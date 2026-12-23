//! `mesa bots goals`, `milestones` and `reading`: a bot's goals listed, and changed by the person;
//! a reading is a fact, which the bot records itself.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::home::setup_brief;
use crate::bots::{goals, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "bots goals" => list(call),
        "bots reading" => reading(call),
        _ => change(call),
    }
}

fn list(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    let goals = bot["goals"].as_array().cloned().unwrap_or_default();
    let mut lines = Vec::new();
    let text = |item: &Value, key: &str| item[key].as_str().unwrap_or_default().to_owned();
    let state = |item: &Value| match item["state"].as_str() {
        Some("active") | None => String::new(),
        Some(state) => format!(" ({state})"),
    };
    for goal in &goals {
        lines.push(format!(
            "{} {}{}",
            text(goal, "id"),
            text(goal, "text"),
            state(goal)
        ));
        for milestone in goals::milestones(goal) {
            let readings = milestone["readings"].as_array();
            let last = readings
                .and_then(|r| r.last())
                .map_or("no reading yet".to_owned(), |r| {
                    format!(
                        "{} on {}",
                        text(r, "value"),
                        text(r, "at").split('T').next().unwrap_or_default()
                    )
                });
            let target = milestone["target"].as_str();
            lines.push(format!(
                "  {} {}{}: {}{}, {last}",
                text(milestone, "id"),
                text(milestone, "text"),
                state(milestone),
                text(milestone, "measure"),
                target.map_or(String::new(), |t| format!(", target {t}")),
            ));
        }
    }
    if lines.is_empty() {
        lines.push(format!("{} has no goal yet", text(&bot, "name")));
    }
    Ok(say_data(call.json, &json!(goals), &lines.join("\n")))
}

/// The state `verb` gives an item, from those it takes one from.
fn next_state(verb: &str) -> Option<(&'static str, &'static [&'static str])> {
    match verb {
        "pause" => Some(("paused", &["active"])),
        "resume" => Some(("active", &["paused"])),
        "done" => Some(("done", &["active", "paused"])),
        "reopen" => Some(("active", &["done"])),
        _ => None,
    }
}

/// `bots goals <verb>` and `bots milestones <verb>`.
fn change(call: &Call) -> Result<ExitCode, Failure> {
    let verb = call.name.rsplit(' ').next().unwrap_or_default();
    let of_goal = call.name.starts_with("bots goals ");
    let what = if of_goal { "goal" } else { "milestone" };
    let id = call.arg(what);
    let given = |flag| call.values.value(flag).map(|value| (flag, value));
    let (name, item) = store::update(call, |bots| {
        let name = call.arg("name");
        let at = store::position(bots, name).ok_or_else(|| store::unknown(name))?;
        let bot = &mut bots[at];
        let item = goals::change(bot, |goals| {
            if verb == "add" && of_goal {
                return goals::add(goals, call.arg("text"), "active");
            }
            if verb == "add" {
                let fields: Vec<_> = [
                    Some(("text", call.arg("text"))),
                    given("measure"),
                    given("target"),
                ]
                .into_iter()
                .flatten()
                .collect();
                return goals::add_milestone(goals, call.arg("goal"), &fields);
            }
            let item = if of_goal {
                goals::goal(goals, id)?
            } else {
                goals::milestone(goals, id)?
            };
            if verb == "remove" {
                let gone = item.clone();
                goals::remove(goals, id);
                return Ok(gone);
            }
            if let Some((next, from)) = next_state(verb) {
                let now = item["state"].as_str().unwrap_or_default();
                if !from.contains(&now) {
                    return Err(Failure::usage(format!("{what} {id} is {now}")));
                }
                goals::put(item, &[("state", next)])?;
                return Ok(item.clone());
            }
            let text = call.one("text").map(|text| ("text", text));
            let fields: Vec<_> = [text, given("text"), given("measure"), given("target")]
                .into_iter()
                .flatten()
                .collect();
            if fields.is_empty() {
                let message = "say what to change: --text, --measure or --target";
                return Err(Failure::usage(message));
            }
            goals::put(item, &fields)?;
            Ok(item.clone())
        })?;
        if !of_goal {
            setup_brief::settle(bot);
        }
        Ok((bot["name"].clone(), item))
    })?;
    let shown = |key: &str| item[key].as_str().unwrap_or_default();
    let said = match verb {
        "remove" => format!("removed {what} {}", shown("id")),
        _ => format!(
            "{what} {} ({}): {}",
            shown("id"),
            shown("state"),
            shown("text")
        ),
    };
    Ok(say_data(
        call.json,
        &json!({"bot": name, what: item}),
        &said,
    ))
}

fn reading(call: &Call) -> Result<ExitCode, Failure> {
    let name = crate::bots::note::memory::named(call, Some(call.arg("name")))?;
    let id = call.arg("milestone");
    let reading = store::update(call, |bots| {
        let at = store::position(bots, &name).ok_or_else(|| store::unknown(&name))?;
        goals::change(&mut bots[at], |goals| {
            goals::read(goals, id, call.arg("value"), call.values.value("note"))
        })
    })?;
    let said = format!(
        "{name} {id}: {}",
        reading["value"].as_str().unwrap_or_default()
    );
    let data = json!({"bot": name, "milestone": id, "reading": reading});
    Ok(say_data(call.json, &data, &said))
}
