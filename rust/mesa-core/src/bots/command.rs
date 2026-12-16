//! The commands of `mesa bots`, each to its owner, and `mesa bots show`: a bot's record and its note
//! read together.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::cost::Costs;
use crate::bots::crew::Crew;
use crate::bots::{fields, note, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let done = match call.name.as_str() {
        "bots list" => crate::bots::list::list(call),
        "bots show" => show(call),
        "bots create" => crate::bots::create::create(call),
        "bots templates" => crate::bots::templates::command::list(call),
        "bots avatars" => crate::bots::avatar::list(call),
        "bots set" if call.values.given("check") => crate::bots::set::check(call),
        "bots set" => {
            crate::bots::home::alone(call, call.arg("name"), |_| crate::bots::set::set(call))
        }
        "bots chat" => crate::bots::home::chat(call),
        "bots ask" => crate::bots::home::ask(call),
        "bots pause" => crate::bots::pause::pause(call),
        "bots resume" => crate::bots::pause::resume(call),
        "bots fresh" => crate::bots::pause::alone(call, call.arg("name"), |_| {
            crate::bots::home::alone(call, call.arg("name"), |bot| {
                crate::bots::fresh::fresh(call, bot)
            })
        }),
        "bots heartbeat" => crate::bots::proactive::heartbeat(call),
        "bots checkins" => crate::bots::proactive::checkins(call),
        "bots propose" | "bots proposals" | "bots apply" | "bots decline" | "bots undo"
        | "bots ask-again" => crate::bots::proposals::command::answer(call),
        "bots export" => crate::bots::transfer::export(call),
        "bots import" => crate::bots::transfer::import(call),
        name if name.starts_with("bots suggest") => crate::bots::suggest::command::answer(call),
        name if name.starts_with("bots signoff") => crate::bots::signoff::command::answer(call),
        "bots reading" => crate::bots::goals_command::answer(call),
        name if name.starts_with("bots goals") || name.starts_with("bots milestones") => {
            crate::bots::goals_command::answer(call)
        }
        "bots items" => crate::bots::item_view::list(call),
        "bots items show" => crate::bots::item_view::show(call),
        name if name.starts_with("bots items ") => crate::bots::items::answer(call),
        "bots reports" => crate::bots::reports::reports(call),
        "bots dashboard" | "bots dashboard keep" | "bots dashboard discard" => {
            crate::bots::dashboard::answer(call)
        }
        "bots usage" => crate::bots::usage::usage(call),
        "bots remember" => crate::bots::memory::remember(call),
        "bots forget" => crate::bots::memory::forget(call),
        "bots remove" => crate::bots::home::alone(call, call.arg("name"), |bot| {
            crate::bots::remove::remove(call, bot)
        }),
        _ => return None,
    };
    Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
}

fn show(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    let bot = store::get(call, call.arg("name"))?;
    let crew = Crew::load(call)?;
    let name = words(&bot["name"]);
    let waiting = crate::bots::held::waiting(call, &bot)?;
    let costs = Costs::load(call).ok();
    let proactive = crate::bots::proactive::block(call, &bot, costs.as_ref())?;
    let asks = crate::bots::asks::show::block(call, &bot)?;
    let mut data = shown(&config, bot)?;
    data["asks"] = asks;
    data["waiting"] = json!(waiting);
    data["proactive"] = proactive;
    data["home"] = crew
        .home(&name)
        .map_or(Value::Null, |home| home["id"].clone());
    let sessions: Vec<Value> = crew.live(&name).into_iter().map(session_row).collect();
    data["sessions"] = json!(sessions);
    let mut rules = crate::automations::rules::of_bot(call, &name)?;
    let runs = crate::bots::proactive::Runs::load(call)?;
    for rule in &mut rules {
        rule["next"] = json!(runs.next(rule));
        rule["last"] = json!(runs.last(|of| of["name"] == rule["name"]));
        rule["weeklyCost"] = costs.as_ref().map_or(Value::Null, |c| c.a_week(rule));
    }
    data["rules"] = json!(rules);
    let text = crate::shared::yaml::write(&data, None);
    Ok(say_data(call.json, &data, text.trim_end()))
}

/// A session of the bot, its Home or one under it, as an agent reads a row of the board.
fn session_row(record: &Value) -> Value {
    let mut record = record.clone();
    record["managed"] = json!(true);
    crate::cli::commands::agent_row(&record)
}

/// The record `bot` with what its note says.
pub(crate) fn shown(config: &Value, mut bot: Value) -> Result<Value, Failure> {
    let name = bot["name"].as_str().unwrap_or_default().to_owned();
    let body = note::body(config, &name)?;
    bot["purpose"] = json!(note::purpose(&body));
    bot["memory"] = json!(note::memory(&body));
    bot["note"] = json!(note::path(&name));
    Ok(fields::settled(bot))
}

pub(crate) fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

pub(crate) fn taken(name: &str) -> Failure {
    Failure::new("usage", format!("there is a bot named {name} already"))
}
