//! `mesa bots memory`: a bot's memory read, a line of it edited, a change undone, and its upkeep set
//! or started by the person. `remember` and `forget` are bots/note/memory.rs's.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::memory::{log, upkeep, view};
use crate::bots::note::{self, Change, Recorded, memory};
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let change = match call.name.as_str() {
        "bots memory edit" => memory::edit,
        "bots memory undo" => undo,
        "bots memory upkeep" => schedule,
        "bots memory tidy" => tidy,
        _ => return view::show(call),
    };
    if let Err(refused) = crate::vault::save::writable(call.json) {
        return Ok(refused);
    }
    let name = memory::named(call, Some(call.arg("name")))?;
    let config = crate::profile::config::opened(call)?;
    let bot = store::get(call, &name)?;
    let (text, recorded) = change(call, &config, &bot)?;
    // Read again, as a tidy-up can outlast a rename.
    let bots = store::list(call)?;
    let bot = store::by_id(&bots, &bot["id"]).ok_or_else(|| store::unknown(&name))?;
    let data = view::shown(call, &config, bot)?;
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, recorded,
    ))
}

fn undo(call: &Call, config: &Value, bot: &Value) -> Result<(String, Recorded), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let of = Change {
        bot: name,
        renamed: None,
        said: &format!("Undid a change of the memory of bot {name}"),
    };
    let vault = note::vault(config);
    let edit = |body: &mut String| log::undo(call, bot, call.one("id"), body);
    let (change, recorded) = note::change_then(call, config, &of, edit, |change| {
        log::undone(call, vault, bot, &change)?;
        Ok(change)
    })?;
    let text = format!(
        "undid {} of {name}'s memory",
        change["id"].as_str().unwrap_or_default()
    );
    Ok((text, recorded))
}

fn schedule(call: &Call, _: &Value, bot: &Value) -> Result<(String, Recorded), Failure> {
    let every = call.arg("every");
    if !["off", "nightly", "weekly"].contains(&every) {
        let message = format!("upkeep is off, nightly or weekly, not {every}");
        return Err(Failure::usage(message));
    }
    log::KEPT.update(call, bot, |entry| {
        entry["every"] = json!(every);
        entry["since"] = json!(crate::shared::state::now_iso());
    })?;
    let name = bot["name"].as_str().unwrap_or_default();
    let on = every != "off";
    let warning = on.then(|| crate::automations::scheduler::missing(call, true));
    let text = format!("{name}'s memory upkeep: {every}");
    Ok((text, (Value::Null, warning.flatten())))
}

fn tidy(call: &Call, config: &Value, bot: &Value) -> Result<(String, Recorded), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let (last, recorded) = upkeep::tidy(call, config, bot)?;
    let entry = log::KEPT.of(call, bot)?;
    let text = match last["outcome"].as_str() {
        Some("tidied") => {
            let changes = entry["changes"].as_array().into_iter().flatten();
            let change = changes
                .into_iter()
                .find(|change| change["id"] == last["change"]);
            format!(
                "tidied {name}'s memory: {}",
                change.map(view::said).unwrap_or_default()
            )
        }
        Some("skipped") => format!(
            "not tidied: {}",
            match last["reason"].as_str() {
                Some("paused") => format!("{name} is paused"),
                Some("busy") => format!("{name} is busy"),
                Some("budget") => format!("{name} has spent its weekly budget"),
                _ => "nothing changed since the last time".to_owned(),
            }
        ),
        _ => format!("{name}'s memory needs no tidying"),
    };
    Ok((text, recorded))
}
