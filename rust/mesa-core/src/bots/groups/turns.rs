//! The turns of a group run: each typed into the separate chat its member has for the group, and its
//! answer taken from the hook that ends it. A turn starts in a process of its own (`begin`), as an
//! agent takes seconds to start and neither a hook nor the app waits for that.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::{log, prompt, round, store};
use crate::bots::crew::{self, Crew};
use crate::bots::home::chats;
use crate::bots::{store as bots, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::input::send;
use crate::shared::formats::schema::{iso_ms, js_trim};
use crate::shared::state::{now_iso, now_ms};

/// A turn whose agent did not start by then never will.
pub(crate) const STARTING_MS: i64 = 180_000;
/// An agent seen idle this long in its turn was stopped: no hook says so.
const IDLE_MS: i64 = 15_000;

/// Starts what waits in `group`, beside this process; one that does not start is found by `settled`.
pub(crate) fn begin(call: &Call, group: &Value) {
    let id = group["id"].as_str().unwrap_or_default();
    crate::bots::beside::begin(call, &["bots", "groups", "go", id]);
}

/// `mesa bots groups go`: every turn that can start now, one after the other.
pub(crate) fn go(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    let mut started = Vec::new();
    loop {
        let group = store::get(call, call.arg("group"))?;
        let claimed = log::change(call, &group, |state| {
            let next = round::next(state)?;
            let turn = round::turn_mut(state, next["id"].as_str()?)?;
            turn["state"] = json!("starting");
            turn["at"] = json!(now_iso());
            Some(turn.clone())
        })?;
        let Some(turn) = claimed else { break };
        let id = turn["id"].as_str().unwrap_or_default();
        match typed(call, &group, &turn) {
            Ok((session, read)) => {
                let goes_on = log::change(call, &group, |state| {
                    let bot = turn["bot"].as_str().unwrap_or_default();
                    state["chats"][bot] = json!({"session": session, "seen": read});
                    let turn = round::turn_mut(state, id)?;
                    turn["session"] = json!(session);
                    if turn["state"] == "starting" {
                        turn["state"] = json!("running");
                    }
                    (turn["state"] != "stopped").then_some(())
                })?;
                if goes_on.is_none() {
                    interrupt(call, &session)?;
                }
                started.push(json!({"turn": id, "session": session}));
            }
            Err(failure) => {
                let team = store::team(&group, &bots::list(call)?);
                log::change(call, &group, |state| {
                    round::failed(state, &team, id, &failure.message);
                })?;
            }
        }
    }
    let said = format!("started {} turns", started.len());
    Ok(say_data(call.json, &json!({"started": started}), &said))
}

/// `turn` typed into its member's chat: the session, and up to which message it has read.
fn typed(call: &Call, group: &Value, turn: &Value) -> Result<(String, u64), Failure> {
    let all = bots::list(call)?;
    let bot = bots::by_id(&all, &turn["bot"])
        .ok_or_else(|| Failure::new("not_found", "it was removed"))?;
    let name = bot["name"].as_str().unwrap_or_default();
    if bots::is_paused(bot) {
        return Err(Failure::usage("it is paused"));
    }
    if usage::over_budget(call, bot)? {
        return Err(Failure::usage("it has spent its weekly budget"));
    }
    // A bot can be kept to its projects after it joined.
    let members = group["members"].as_array().map(Vec::as_slice);
    store::together(&all, members.unwrap_or_default())?;
    let team = store::team(group, &all);
    let state = log::read(call, group)?;
    let messages = state["messages"].as_array().cloned().unwrap_or_default();
    let chat = &state["chats"][turn["bot"].as_str().unwrap_or_default()];
    let title = format!("Group: {}", group["name"].as_str().unwrap_or_default());
    let text = |new: bool| {
        let seen = match new {
            true => 0,
            false => chat["seen"].as_u64().unwrap_or_default(),
        };
        prompt::text(group, &team, turn, &messages, seen)
    };
    let also = Map::from_iter([("botGroup".to_owned(), group["id"].clone())]);
    let session = chats::go_on(call, name, chat["session"].as_str(), (title, also), text)?;
    Ok((session, messages.len() as u64))
}

/// The turn of the session `r` of a member ended, as the hook event `line` says, whose whole
/// `payload` has its last words: they are posted in the group, and what follows starts.
pub(crate) fn ended(call: &Call, r: &Value, line: &Map<String, Value>, payload: &Value) {
    // Best effort: a group that is gone or does not read must not fail the agent's hook.
    let _ = answer(call, r, line, payload);
}

fn answer(
    call: &Call,
    r: &Value,
    line: &Map<String, Value>,
    payload: &Value,
) -> Result<(), Failure> {
    let group = store::get(call, r["botGroup"].as_str().unwrap_or_default())?;
    let all = bots::list(call)?;
    let at = bots::position(&all, r["bot"].as_str().unwrap_or_default());
    let Some(bot) = at.and_then(|at| all[at]["id"].as_str()) else {
        return Ok(());
    };
    let team = store::team(&group, &all);
    if !team.members.iter().any(|(id, _)| id == bot) {
        return Ok(());
    }
    let events = crate::profile::context::path_of(call, "events");
    let id = r["id"].as_str().unwrap_or_default();
    let logged = crate::hooks::events::read(events.as_ref(), id).unwrap_or_default();
    let asked = logged.iter().rfind(|e| e["event"] == "UserPromptSubmit");
    let prompt = asked.and_then(|e| e["payload"]["prompt"].as_str());
    let prompt = prompt.unwrap_or_default();
    if crate::bots::home::brief::only_briefed(&logged) {
        return Ok(());
    }
    let text = js_trim(
        payload["last_assistant_message"]
            .as_str()
            .unwrap_or_default(),
    );
    let failed = line["event"] == "StopFailure";
    let now = line["at"].as_str().and_then(iso_ms).unwrap_or_else(now_ms);
    let since = |at: &Value| now - at.as_str().and_then(iso_ms).unwrap_or(now);
    let waits = log::change(call, &group, |state| {
        let turns = state["turns"].as_array().cloned().unwrap_or_default();
        let marked = turns
            .iter()
            .find(|turn| prompt.starts_with(&prompt::mark(turn)));
        if marked.is_some_and(|turn| turn["state"] == "stopped") {
            return false;
        }
        let open = |turn: &&Value| {
            turn["bot"] == bot && round::is_open(turn) && turn["state"] != "waiting"
        };
        // Typed while another turn ran, it can reach the agent through that one's own hook.
        let through = |turn: &&Value| {
            let after = |e: &Map<String, Value>| {
                e["event"] == "StopContinued" && e["at"].as_str() >= turn["at"].as_str()
            };
            logged.iter().any(after)
        };
        let turn = marked
            .filter(open)
            .or_else(|| turns.iter().filter(open).find(through));
        match turn.and_then(|turn| turn["id"].as_str()) {
            Some(turn) if failed || text.is_empty() => {
                // Its words stay in its chat: the others read the reason as Mesa's.
                let why = match failed {
                    true => "its turn failed, as its chat says",
                    false => "its turn ended without an answer",
                };
                round::failed(state, &team, turn, why);
            }
            Some(turn) => {
                let began = |e: &&Map<String, Value>| {
                    e["event"] == "UserPromptSubmit" || e["event"] == "StopContinued"
                };
                let took = logged.iter().rfind(began).map_or(0, |e| since(&e["at"]));
                round::answered(state, &team, turn, text, took);
            }
            None if failed || text.is_empty() => {}
            None => round::volunteered(state, &team, bot, text),
        }
        round::next(state).is_some()
    })?;
    if waits {
        begin(call, &group);
    }
    Ok(())
}

/// The state of `group`, each turn that cannot end any more ended: one whose member was paused, whose
/// session is gone, or that somebody stopped in its chat.
pub(crate) fn settled(call: &Call, group: &Value) -> Result<Value, Failure> {
    let state = log::read(call, group)?;
    let turns = state["turns"].as_array().into_iter().flatten();
    let open: Vec<&Value> = turns.filter(|turn| round::is_open(turn)).collect();
    if open.is_empty() {
        return Ok(state);
    }
    let all = bots::list(call)?;
    let (crew, rows) = (Crew::load(call)?, crew::board(call)?);
    let age = |at: &Value| now_ms() - at.as_str().and_then(iso_ms).unwrap_or_else(now_ms);
    let busy = |turn: &Value| {
        let session = crew.heir(turn["session"].as_str().unwrap_or_default());
        let row = rows.iter().find(|row| row["id"] == session);
        row.is_some_and(|row| row["lastState"]["state"] == "working" || send::waiting(row))
    };
    let why = |turn: &Value| {
        if turn["state"] == "waiting" {
            return None;
        }
        if bots::by_id(&all, &turn["bot"]).is_some_and(bots::is_paused) {
            return Some("it was paused");
        }
        if turn["state"] == "starting" {
            return (age(&turn["at"]) > STARTING_MS).then_some("its agent did not start");
        }
        let session = crew.heir(turn["session"].as_str().unwrap_or_default());
        let row = rows.iter().find(|row| row["id"] == session);
        if row.is_none_or(crew::is_over) {
            return Some("its chat ended");
        }
        (!busy(turn) && age(&turn["idleAt"]) > IDLE_MS).then_some("its turn was stopped")
    };
    // Since when each is idle, kept: its agent can still be at its brief when a turn is typed.
    let turned: Vec<(&str, bool)> = (open.iter())
        .filter(|turn| turn["state"] == "running" && busy(turn) == turn["idleAt"].is_string())
        .filter_map(|turn| Some((turn["id"].as_str()?, !busy(turn))))
        .collect();
    let over: Vec<(&str, &str)> = open
        .iter()
        .filter_map(|turn| Some((turn["id"].as_str()?, why(turn)?)))
        .collect();
    let team = store::team(group, &all);
    let state = match over.is_empty() && turned.is_empty() {
        true => state,
        false => log::change(call, group, |state| {
            for (id, idle) in &turned {
                if let Some(turn) = round::turn_mut(state, id) {
                    turn["idleAt"] = if *idle { json!(now_iso()) } else { Value::Null };
                }
            }
            for (id, why) in &over {
                round::failed(state, &team, id, why);
            }
            state.clone()
        })?,
    };
    if round::next(&state).is_some() {
        begin(call, group);
    }
    Ok(state)
}

/// Every turn of `group` stopped, or those of the member named `bot`, which the others go on without:
/// how many.
pub(crate) fn stop(
    call: &Call,
    group: &Value,
    bot: Option<&str>,
) -> Result<(usize, Vec<String>), Failure> {
    let ran = match bot {
        None => log::change(call, group, round::stop)?,
        Some(name) => {
            let team = store::team(group, &bots::list(call)?);
            let named = |(_, member): &&(String, String)| member.eq_ignore_ascii_case(name);
            let (id, _) = (team.members.iter().find(named))
                .ok_or_else(|| Failure::usage(format!("{name} is not in {}", group["name"])))?;
            let (ran, waits) = log::change(call, group, |state| {
                (
                    round::stop_one(state, &team, id),
                    round::next(state).is_some(),
                )
            })?;
            if waits {
                begin(call, group);
            }
            ran
        }
    };
    let mut warnings = Vec::new();
    for session in ran.iter().filter_map(|turn| turn["session"].as_str()) {
        if let Err(failure) = interrupt(call, session) {
            warnings.push(format!("{session} was not stopped: {}", failure.message));
        }
    }
    Ok((ran.len(), warnings))
}

fn interrupt(call: &Call, session: &str) -> Result<(), Failure> {
    let crew = Crew::load(call)?;
    match crew
        .record(crew.heir(session))
        .filter(|r| !crew::is_over(r))
    {
        Some(r) => crate::sessions::ops::interrupt_turn(call, r).map_err(Failure::internal),
        None => Ok(()),
    }
}
