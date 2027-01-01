//! The apps a bot may use: what its agent has, as `mesa bots apps` lists it, and those the person
//! turned off, which its sessions and its workers start without (agents/apps).

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::apps::{self, App, Origin};
use crate::bots::crew::{self, Crew, workers};
use crate::bots::{home, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// What an app is called, its key, and each server of the agent that is it.
struct Row<'a> {
    key: String,
    name: &'a str,
    apps: Vec<&'a App>,
    on: bool,
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let (off, on) = (call.values.values("off"), call.values.values("on"));
    if off.is_empty() && on.is_empty() {
        let (data, text) = shown(call, &store::get(call, call.arg("name"))?)?;
        return Ok(say_data(call.json, &data, &text));
    }
    crew::refuse_from_a_bot(&Crew::load(call)?, "choosing a bot's apps")?;
    home::alone(call, call.arg("name"), |bot| {
        change(call, bot, &off, &on)?;
        let (data, text) = shown(call, &store::get(call, call.arg("name"))?)?;
        Ok(say_data(call.json, &data, &text))
    })
}

/// The apps the bot's agent has where its chat runs, and why a file of it did not read.
fn listed(call: &Call, bot: &Value) -> Result<apps::Listed, Failure> {
    let folder = match bot["project"].as_str() {
        Some(project) => crate::receipts::record_scope::project_path(call, project)?,
        None => crate::profile::context::home(),
    };
    apps::listed(bot["agent"].as_str().unwrap_or_default(), &[&folder])
}

/// A row for each app, by name: one the agent's own settings keep off only when it is off here too,
/// and one that is off here also when the agent has it no more.
fn rows<'a>(found: &'a [App], off: &'a Value) -> Vec<Row<'a>> {
    let mut rows: Vec<Row> = Vec::new();
    for app in off.as_array().into_iter().flatten() {
        let name = app["name"].as_str().unwrap_or_default();
        let (key, apps) = (apps::key(name), Vec::new());
        if !rows.iter().any(|row| row.key == key) {
            let name = apps::label(name);
            rows.push(Row {
                key,
                name,
                apps,
                on: false,
            });
        }
    }
    for app in found {
        let key = apps::key(&app.name);
        match rows.iter_mut().find(|row| row.key == key) {
            Some(row) => {
                // A connector's is the name the person knows.
                if app.origin == Origin::Connector {
                    row.name = apps::label(&app.name);
                }
                row.apps.push(app);
            }
            None if app.disabled => {}
            None => {
                let (name, apps) = (apps::label(&app.name), vec![app]);
                rows.push(Row {
                    key,
                    name,
                    apps,
                    on: true,
                });
            }
        }
    }
    rows.sort_by_key(|row| row.name.to_lowercase());
    rows
}

/// Signed out when any of them is, and not known when none says.
fn signed_in(apps: &[&App]) -> Option<bool> {
    apps.iter().filter_map(|app| app.signed_in).min()
}

fn shown(call: &Call, bot: &Value) -> Result<(Value, String), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let agent = bot["agent"].as_str().unwrap_or_default();
    let found = listed(call, bot)?;
    let rows = rows(&found.apps, &bot["appsOff"]);
    let why = apps::no_switch(agent);
    let crew = Crew::load(call)?;
    let waiting: Vec<&Value> = crew
        .live(name)
        .into_iter()
        .filter(|r| r["agent"] != "terminal" && !workers::starts_later(r) && behind(bot, r))
        .map(|r| &r["id"])
        .collect();
    let mut text: Vec<String> = Vec::new();
    for row in &rows {
        let from = row
            .apps
            .first()
            .map_or("not set up now", |app| app.origin.word());
        let sign_in = match signed_in(&row.apps) {
            Some(false) => ", needs sign-in",
            Some(true) => ", signed in",
            None => "",
        };
        let on = if row.on { "on" } else { "off" };
        text.push(format!("{on:<3}  {}  ({from}{sign_in})", row.name));
    }
    if rows.is_empty() {
        text.push(format!("{agent} has no connector or MCP server here"));
    }
    text.extend(why.map(str::to_owned));
    let problem = found.problem.map(|problem| problem.message);
    text.extend(
        problem
            .iter()
            .map(|problem| format!("some may be missing: {problem}")),
    );
    if !waiting.is_empty() {
        let ids: Vec<&str> = waiting.iter().filter_map(|id| id.as_str()).collect();
        text.push(format!(
            "{} keep what they started with until stopped",
            ids.join(", ")
        ));
    }
    let apps: Vec<Value> = rows
        .iter()
        .map(|row| {
            let servers = row.apps.iter();
            let servers = servers.map(|app| json!({"name": app.name, "from": app.origin.word()}));
            json!({"name": row.name, "on": row.on, "signedIn": signed_in(&row.apps),
                "servers": servers.collect::<Vec<_>>()})
        })
        .collect();
    let data = json!({"bot": name, "agent": agent, "apps": apps, "noSwitch": why,
        "problem": problem, "waiting": waiting});
    Ok((data, text.join("\n")))
}

/// Turns the apps named `off` off and those named `on` on, in the bot's record and in those of its
/// sessions, which read theirs when their agent next starts.
fn change(call: &Call, bot: &Value, off: &[&str], on: &[&str]) -> Result<(), Failure> {
    let agent = bot["agent"].as_str().unwrap_or_default();
    if let Some(why) = apps::no_switch(agent).filter(|_| !off.is_empty()) {
        return Err(Failure::usage(why));
    }
    let found = listed(call, bot)?;
    let rows = rows(&found.apps, &bot["appsOff"]);
    let keys = |names: &[&str]| -> Result<Vec<String>, Failure> {
        let known = |name: &&str| {
            let key = apps::key(name);
            let row = rows.iter().find(|row| row.key == key);
            row.map(|row| row.key.clone()).ok_or_else(|| {
                let bot = call.arg("name");
                Failure::new(
                    "not_found",
                    format!("no app {name}; see mesa bots apps {bot}"),
                )
            })
        };
        names.iter().map(known).collect()
    };
    let (off, on) = (keys(off)?, keys(on)?);
    if let Some(both) = off.iter().find(|key| on.contains(key)) {
        return Err(Failure::usage(format!("{both} is given as on and as off")));
    }
    let mut next: Vec<Value> = bot["appsOff"].as_array().cloned().unwrap_or_default();
    next.retain(|app| !on.contains(&apps::key(app["name"].as_str().unwrap_or_default())));
    for row in rows.iter().filter(|row| row.on && off.contains(&row.key)) {
        next.extend(row.apps.iter().map(|app| apps::kept(app)));
    }
    if json!(next) != *bot.get("appsOff").unwrap_or(&json!([])) {
        store::edit(call, &bot["id"], |bot| {
            keep(bot, &next);
            bot.insert("appsAt".into(), json!(crate::shared::state::now_iso()));
        })?;
    }
    let sessions = crew::sessions(call);
    let crew = Crew::load(call)?;
    let mut untold: Vec<&str> = Vec::new();
    for record in crew.live(bot["name"].as_str().unwrap_or_default()) {
        // One that is the bot's only for what it costs has none of its settings. One that a change
        // before could not write is told now.
        let told = *record.get("appsOff").unwrap_or(&json!([])) == json!(next);
        if record.get("permissionMode").is_none() || told {
            continue;
        }
        let id = record["id"].as_str().unwrap_or_default();
        let kept = crate::sessions::record::store::edit(&sessions, id, |r| {
            keep(r, &next);
            true
        });
        if kept.is_none() {
            untold.push(id);
        }
    }
    if untold.is_empty() {
        return Ok(());
    }
    let ids = untold.join(", ");
    Err(Failure::internal(format!(
        "saved, but not told to {ids}: try again, or stop them"
    )))
}

fn keep(record: &mut Map<String, Value>, off: &[Value]) {
    if off.is_empty() {
        record.shift_remove("appsOff");
    } else {
        record.insert("appsOff".into(), json!(off));
    }
}

/// Whether the agent of `bot`'s session `r` started before the bot's apps were last changed.
pub(crate) fn behind(bot: &Value, r: &Value) -> bool {
    let started = r
        .as_object()
        .map(crate::sessions::host::mode_kept::started_at);
    let started = started
        .filter(|at| !at.is_empty())
        .or(r["startedAt"].as_str());
    bot["appsAt"]
        .as_str()
        .is_some_and(|at| started.unwrap_or_default() < at)
}

/// Why `agent` cannot run for a bot whose `appsOff` is `off`.
pub(crate) fn refusal(agent: &str, off: Option<&Value>) -> Option<String> {
    off?.as_array().filter(|off| !off.is_empty())?;
    apps::no_switch(agent)
        .map(|why| format!("{why}: turn the bot's apps on first, or use claude or codex"))
}

/// The `appsOff` of the bot whose session runs this mesa.
pub(crate) fn of_caller(call: &Call) -> Result<Option<Value>, Failure> {
    if crate::profile::context::window_id().is_none() {
        return Ok(None);
    }
    let bots = store::list(call)?;
    if bots.is_empty() {
        return Ok(None);
    }
    let crew = Crew::load(call)?;
    let at = crew
        .caller_bot()
        .and_then(|name| store::position(&bots, name));
    Ok(at.and_then(|at| bots[at].get("appsOff").cloned()))
}
