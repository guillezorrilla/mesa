//! `mesa bots look`: what a bot suggests, when it looks around, and a look started by the person.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::look_around::{look, store, view};
use crate::bots::store as bots;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::text::untrusted::clean;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let bot = bots::get(call, call.arg("name"))?;
    let text = match call.name.as_str() {
        "bots look schedule" => Some(schedule(call, &bot)?),
        "bots look now" => {
            let config = crate::profile::config::opened(call)?;
            Some(view::went(&look::look(call, &config, &bot)?))
        }
        "bots look start" => {
            let started = store::settle(call, &bot, call.arg("id"), "started")?;
            return Ok(say_data(
                call.json,
                &started,
                started["ask"].as_str().unwrap_or_default(),
            ));
        }
        "bots look dismiss" => {
            let gone = store::settle(call, &bot, call.arg("id"), "dismissed")?;
            let title = gone["title"].as_str().unwrap_or_default();
            Some(format!("dismissed: {title}"))
        }
        _ => None,
    };
    let data = view::shown(call, &bot)?;
    let text = match (call.name.as_str(), text) {
        ("bots look dismiss", Some(text)) => text,
        ("bots look schedule", Some(warning)) => {
            format!("{}{warning}", view::setting(&data))
        }
        (_, Some(went)) => format!("{went}\n{}", view::said(&data)),
        (_, None) => view::said(&data),
    };
    Ok(say_data(call.json, &data, &text))
}

/// Sets when `bot` looks around, and gives the line that says what is missing for it.
fn schedule(call: &Call, bot: &Value) -> Result<String, Failure> {
    let every = call.arg("every");
    let on = store::EVERY.iter().any(|(name, _)| *name == every);
    if !on && every != "off" {
        let message = format!("looking around is off, 4h, twice or morning, not {every}");
        return Err(Failure::usage(message));
    }
    if on && !look::reads_only(bot) {
        let agent = bot["agent"].as_str().unwrap_or_default();
        let message =
            format!("Mesa cannot hold {agent} to reading, so this bot cannot look around");
        return Err(Failure::usage(message));
    }
    let weekdays = match call.values.value("weekdays") {
        None => None,
        Some("on") => Some(true),
        Some("off") => Some(false),
        Some(other) => {
            let message = format!("--weekdays is on or off, not {other}");
            return Err(Failure::usage(message));
        }
    };
    let focus = call.values.value("focus").map(clean);
    if focus
        .as_ref()
        .is_some_and(|f| f.chars().count() > store::FOCUS_CHARS)
    {
        let message = format!("a focus is at most {} characters", store::FOCUS_CHARS);
        return Err(Failure::usage(message));
    }
    store::KEPT.update(call, bot, |entry| {
        // A time that passed before it was set is never caught up.
        entry["since"] = json!(crate::shared::state::now_iso());
        entry["every"] = json!(every);
        if let Some(weekdays) = weekdays {
            entry["weekdays"] = json!(weekdays);
        }
        match focus {
            Some(focus) if focus.is_empty() => {
                entry
                    .as_object_mut()
                    .map(|entry| entry.shift_remove("focus"));
            }
            Some(focus) => entry["focus"] = json!(focus),
            None => {}
        }
    })?;
    let missing = crate::automations::scheduler::missing(call, on);
    Ok(missing.map_or_else(String::new, |missing| format!("\n{missing}")))
}
