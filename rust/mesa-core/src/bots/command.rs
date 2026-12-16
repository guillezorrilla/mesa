//! `mesa bots create`, `show` and `set`: a bot's record and its note, made, read and
//! changed together.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::cost::Costs;
use crate::bots::crew::{self, Crew};
use crate::bots::note::{self, Change, Recorded};
use crate::bots::{avatar, fields, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let done = match call.name.as_str() {
        "bots list" => crate::bots::list::list(call),
        "bots show" => show(call),
        "bots create" => create(call),
        "bots avatars" => crate::bots::avatar::list(call),
        "bots set" if call.values.given("check") => check(call),
        "bots set" => crate::bots::home::alone(call, call.arg("name"), |_| set(call)),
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
        "bots reading" => crate::bots::goals_command::answer(call),
        name if name.starts_with("bots goals") || name.starts_with("bots milestones") => {
            crate::bots::goals_command::answer(call)
        }
        "bots reports" => crate::bots::reports::reports(call),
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
    let mut data = shown(&config, bot)?;
    data["waiting"] = json!(waiting);
    data["proactive"] = proactive;
    data["home"] = crew
        .home(&name)
        .map_or(Value::Null, |home| home["id"].clone());
    let sessions: Vec<Value> = crew.live(&name).into_iter().map(session_row).collect();
    data["sessions"] = json!(sessions);
    let mut rules = crate::automations::rules::of_bot(call, &name)?;
    for rule in &mut rules {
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
fn shown(config: &Value, mut bot: Value) -> Result<Value, Failure> {
    let name = bot["name"].as_str().unwrap_or_default().to_owned();
    let body = note::body(config, &name)?;
    bot["purpose"] = json!(note::purpose(&body));
    bot["memory"] = json!(note::memory(&body));
    bot["note"] = json!(note::path(&name));
    Ok(fields::settled(bot))
}

/// The agent a new bot runs on with none given: its project's, else the profile's, when a bot
/// can run on it.
fn default_agent(call: &Call, config: &Value, project: Option<&str>) -> Result<String, Failure> {
    let own = match project.filter(|p| !p.is_empty()) {
        Some(project) => {
            let dir = crate::receipts::record_scope::project_path(call, project)?;
            crate::projects::registry::project_full(&dir)?["agent"].clone()
        }
        None => Value::Null,
    };
    let agent = own.as_str().or(config["defaultAgent"].as_str());
    let agent = agent.filter(|a| store::AGENTS.contains(a));
    Ok(agent.unwrap_or("claude").to_owned())
}

fn create(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    crew::refuse_from_a_bot(&Crew::load(call)?, "making a bot")?;
    let given = |flag: &str| call.values.value(flag);
    let id = crate::shared::state::uuid().ok_or_else(|| Failure::internal("no random id"))?;
    let agent = match given("agent") {
        Some(agent) => agent.to_owned(),
        None => default_agent(call, &config, given("project"))?,
    };
    let purpose = given("purpose")
        .map(|text| note::checked_purpose(&config, text))
        .transpose()?;
    let (bot, kept, recorded) = store::update(call, |bots| {
        let name = call.arg("name");
        if store::position(bots, name).is_some() {
            return Err(taken(name));
        }
        let mut bot = json!({"id": id});
        fields::put(&mut bot, "name", name)?;
        fields::put(&mut bot, "agent", &agent)?;
        for key in ["avatar", "project", "model", "effort"] {
            if let Some(value) = given(key) {
                fields::put(&mut bot, key, value)?;
            }
        }
        if bot.get("avatar").is_none() {
            let taken = avatar::taken(bots);
            let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
            bot["avatar"] = json!(avatar::pick(&words(&bot["name"]), &taken));
        }
        fields::check(call, &bot)?;
        let name = bot["name"].as_str().unwrap_or_default().to_owned();
        let kept = note::exists(&config, &name);
        let of = Change {
            bot: &name,
            renamed: None,
            said: &format!("Made bot {name}"),
        };
        let ((), recorded) = note::change(call, &config, &of, |body| {
            if let Some(purpose) = &purpose {
                note::set_purpose(body, purpose);
            }
            Ok(())
        })?;
        bots.push(bot.clone());
        Ok((bot, kept, recorded))
    })?;
    let data = shown(&config, bot)?;
    let (name, path) = (words(&data["name"]), words(&data["note"]));
    let text = if kept {
        format!("made bot {name}; it keeps the memory in {path}, which was there already")
    } else {
        format!("made bot {name}; its purpose and memory are in {path}")
    };
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, recorded,
    ))
}

fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn taken(name: &str) -> Failure {
    Failure::new("usage", format!("there is a bot named {name} already"))
}

/// Where the bot the command names is in `bots`, and its record with `pairs` put in and checked.
fn changed(call: &Call, bots: &[Value], pairs: &[(&str, &str)]) -> Result<(usize, Value), Failure> {
    let name = call.arg("name");
    let at = store::position(bots, name).ok_or_else(|| store::unknown(name))?;
    let mut next = bots[at].clone();
    for (key, value) in pairs.iter().filter(|(key, _)| *key != "purpose") {
        fields::put(&mut next, key, value)?;
    }
    let now = words(&next["name"]);
    if store::position(bots, &now).is_some_and(|other| other != at) {
        return Err(taken(&now));
    }
    fields::check(call, &next)?;
    Ok((at, next))
}

/// Each of `pairs` and when it applies; `keep` are the sessions that keep their permission mode.
fn changes(pairs: &[(&str, &str)], keep: &[String]) -> Vec<Value> {
    pairs
        .iter()
        .map(|(key, _)| {
            if *key == "permissionMode" && !keep.is_empty() {
                return json!({"key": key, "applies": fields::NEXT, "unchanged": keep});
            }
            json!({"key": key, "applies": fields::applies(key)})
        })
        .collect()
}

/// `mesa bots set --check`: when each change would apply and which ask for `--widen`.
fn check(call: &Call) -> Result<ExitCode, Failure> {
    let pairs = fields::pairs(call.rest("pairs"))?;
    let config = crate::profile::config::opened(call)?;
    if let Some((_, text)) = pairs.iter().find(|(key, _)| *key == "purpose") {
        note::checked_purpose(&config, text)?;
    }
    let bots = store::list(call)?;
    let (at, next) = changed(call, &bots, &pairs)?;
    if next["name"] != bots[at]["name"] {
        note::refuse_taken(&config, &words(&next["name"]))?;
    }
    let crew = Crew::load(call)?;
    let live = crew.live(bots[at]["name"].as_str().unwrap_or_default());
    let keep = if pairs.iter().any(|(key, _)| *key == "permissionMode") {
        crate::bots::workers::keep_theirs(&live, crate::bots::workers::permission(&next))
    } else {
        Vec::new()
    };
    let changes = changes(&pairs, &keep);
    let widens = fields::widened(&bots[at], &next);
    let mut text: Vec<String> = changes
        .iter()
        .map(|c| format!("{}: {}", words(&c["key"]), words(&c["applies"])))
        .collect();
    if !widens.is_empty() {
        text.push(format!("asks for --widen: {}", widens.join(", ")));
    }
    let data = json!({"changes": changes, "widens": widens});
    Ok(say_data(call.json, &data, &text.join("\n")))
}

fn set(call: &Call) -> Result<ExitCode, Failure> {
    let pairs = fields::pairs(call.rest("pairs"))?;
    let config = crate::profile::config::opened(call)?;
    let crew = Crew::load(call)?;
    crew::refuse_from_a_bot(&crew, "changing a bot")?;
    let purpose = pairs
        .iter()
        .find(|(key, _)| *key == "purpose")
        .map(|(_, text)| note::checked_purpose(&config, text))
        .transpose()?;
    // shortcut: a full disk between the note and bots.yaml keeps the note's half, put it back
    // when that is ever seen.
    let (was, bot, recorded) = store::update(call, |bots| {
        let (at, next) = changed(call, bots, &pairs)?;
        let (was, now) = (words(&bots[at]["name"]), words(&next["name"]));
        let widened = fields::widened(&bots[at], &next);
        if !widened.is_empty() && !call.values.given("widen") {
            let message = format!(
                "this lets {was} do more without asking you ({}): pass --widen to agree",
                widened.join(", ")
            );
            return Err(Failure::new("usage", message).with(json!({"widens": widened})));
        }
        let renamed = (was != now).then_some(now.as_str());
        let mut recorded: Recorded = (Value::Null, None);
        if purpose.is_some() || renamed.is_some() {
            let said = match renamed {
                Some(now) => format!("Renamed bot {was} to {now}"),
                None => format!("Changed the purpose of bot {was}"),
            };
            let of = Change {
                bot: &was,
                renamed,
                said: &said,
            };
            ((), recorded) = note::change(call, &config, &of, |body| {
                if let Some(purpose) = &purpose {
                    note::set_purpose(body, purpose);
                }
                Ok(())
            })?;
        }
        bots[at] = next.clone();
        Ok((was, next, recorded))
    })?;
    let name = words(&bot["name"]);
    if name != was {
        crew::rename(&crew::sessions(call), &crew, &was, &name)?;
    }
    if pairs
        .iter()
        .any(|(key, _)| ["name", "project"].contains(key))
    {
        crate::automations::rules::follow_bot(call, &was, &bot)?;
    }
    let keep = if pairs.iter().any(|(key, _)| *key == "permissionMode") {
        let mode = crate::bots::workers::permission(&bot);
        // Read again: a session may have started since.
        crate::bots::workers::change_mode(call, &Crew::load(call)?.live(&name), mode)
    } else {
        Vec::new()
    };
    let mut data = shown(&config, bot)?;
    let changes = changes(&pairs, &keep);
    let next = changes.iter().any(|c| c["applies"] == fields::NEXT);
    data["applies"] = json!(if next { fields::NEXT } else { fields::NOW });
    let text: Vec<String> = changes
        .iter()
        .map(|c| {
            let key = words(&c["key"]);
            if c.get("unchanged").is_some() {
                return format!(
                    "{name}: {key} applies to sessions started from now on; {} keep theirs until stopped",
                    keep.join(", ")
                );
            }
            let when = if c["applies"] == fields::NEXT {
                "from its next Home session"
            } else {
                "now"
            };
            format!("{name}: {key} applies {when}")
        })
        .collect();
    data["changes"] = json!(changes);
    Ok(crate::receipts::write::recorded(
        call.json,
        data,
        &text.join("\n"),
        recorded,
    ))
}
