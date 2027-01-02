//! The commands of `mesa bots`, each to its owner, and `mesa bots show`: a bot's record and its note
//! read together.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::cost::Costs;
use crate::bots::crew::Crew;
use crate::bots::goals::proactive::Runs;
use crate::bots::record::fields;
use crate::bots::{note, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let done = match call.name.as_str() {
        "bots list" => crate::bots::list::list(call),
        "bots show" => show(call),
        "bots create" => crate::bots::record::create::create(call),
        "bots templates" => crate::bots::templates::command::list(call),
        "bots avatars" => crate::bots::record::avatar::list(call),
        "bots set" if call.values.given("check") => crate::bots::record::set::check(call),
        "bots set" => crate::bots::home::alone(call, call.arg("name"), |_| {
            crate::bots::record::set::set(call)
        }),
        "bots apps" => crate::bots::apps::answer(call),
        "bots chat" => crate::bots::home::chat(call),
        "bots ask" => crate::bots::home::ask(call),
        name if name.starts_with("bots chats") => crate::bots::home::chats::answer(call),
        name if name.starts_with("bots groups") => crate::bots::groups::command::answer(call),
        name if name.starts_with("bots team") => crate::bots::team::command::answer(call),
        "bots needs" => crate::bots::items::view::home::needs(call),
        "bots overview" => crate::bots::overview::overview(call),
        "bots pass" => crate::bots::passes::command::pass(call),
        "bots passes" => crate::bots::passes::command::list(call),
        "bots send" => crate::bots::home::give::send(call),
        "bots pins" => crate::bots::pins::pins(call),
        "bots pause" => crate::bots::home::pause::pause(call),
        "bots resume" => crate::bots::home::pause::resume(call),
        "bots fresh" => crate::bots::home::pause::alone(call, call.arg("name"), |_| {
            crate::bots::home::alone(call, call.arg("name"), |bot| {
                crate::bots::home::fresh::fresh(call, bot)
            })
        }),
        "bots heartbeat" => crate::bots::goals::proactive::heartbeat(call),
        "bots checkins" => crate::bots::goals::proactive::checkins(call),
        "bots propose" | "bots proposals" | "bots apply" | "bots decline" | "bots undo"
        | "bots ask-again" => crate::bots::proposals::command::answer(call),
        "bots export" => crate::bots::transfer::export(call),
        "bots import" => crate::bots::transfer::import(call),
        name if name.starts_with("bots suggest") => crate::bots::suggest::command::answer(call),
        "bots reading" => crate::bots::goals::command::answer(call),
        name if name.starts_with("bots goals") || name.starts_with("bots milestones") => {
            crate::bots::goals::command::answer(call)
        }
        "bots items" => crate::bots::items::view::list(call),
        "bots items show" => crate::bots::items::view::show(call),
        name if name.starts_with("bots items ") => crate::bots::items::answer(call),
        "bots reports" => crate::bots::note::reports::reports(call),
        "bots dashboard" | "bots dashboard keep" | "bots dashboard discard" => {
            crate::bots::note::dashboard::answer(call)
        }
        "bots checked" => crate::bots::checks::checked(call),
        "bots waits" | "bots waits add" | "bots waits cancel" => crate::bots::waits::answer(call),
        "bots usage" => crate::bots::usage::usage(call),
        "bots remember" => crate::bots::note::memory::remember(call),
        "bots forget" => crate::bots::note::memory::forget(call),
        name if name.starts_with("bots memory") => crate::bots::memory::command::answer(call),
        name if name == "bots look" || name.starts_with("bots look ") => {
            crate::bots::look_around::command::answer(call)
        }
        "bots remove" => crate::bots::home::alone(call, call.arg("name"), |bot| {
            crate::bots::record::remove::remove(call, bot)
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
    let waiting = crate::bots::home::held::waiting(call, &bot)?;
    let costs = Costs::of_wakes(call).ok();
    let proactive = crate::bots::goals::proactive::block(call, &bot, costs.as_ref())?;
    let asks = crate::bots::asks::show::block(call, &bot)?;
    let waits = crate::bots::waits::rows(call, &bot)?;
    let mut data = shown(&config, bot)?;
    data["link"] = json!(crate::bots::link::of(call, "bot", &data["id"]));
    data["asks"] = asks;
    data["waiting"] = json!(waiting);
    data["waits"] = json!(waits);
    data["proactive"] = proactive;
    data["home"] = crew
        .home(&name)
        .map_or(Value::Null, |home| home["id"].clone());
    let sessions: Vec<Value> = crew.live(&name).into_iter().map(session_row).collect();
    data["sessions"] = json!(sessions);
    let mut rules = crate::automations::rules::of_bot(call, &name)?;
    let runs = Runs::load(call)?;
    for rule in &mut rules {
        crate::automations::monitor::checks::describe(rule, &data, &runs.ledger);
        rule["next"] = json!(runs.next(&data, rule));
        let last = runs.last_run(|of| of["name"] == rule["name"]);
        rule["last"] = json!(last.map(Runs::went));
        if let Some(run) = last.filter(|r| rule.get("monitor").is_some() && r["status"] == "done") {
            rule["last"]["checked"] = crate::bots::checks::of_run(&crew, &name, &run["id"]).clone();
        }
        rule["weeklyCost"] = costs
            .as_ref()
            .map_or(Value::Null, |c| c.a_week(rule, &data));
    }
    data["rules"] = json!(rules);
    let text = crate::shared::formats::yaml::write(&data, None);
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
    bot["purpose"] = json!(note::text::purpose(&body));
    bot["memory"] = json!(note::text::memory(&body));
    bot["note"] = json!(note::path(&name));
    Ok(fields::settled(bot))
}

pub(crate) fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

pub(crate) fn taken(name: &str) -> Failure {
    Failure::usage(format!("there is a bot named {name} already"))
}
