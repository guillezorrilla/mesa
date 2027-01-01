//! `mesa bots propose`, the bot's to run, and `proposals`, `apply`, `decline`, `undo` and
//! `ask-again`, with which the person answers.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::bots::home::setup_brief;
use crate::bots::proposals::kinds::name_of;
use crate::bots::proposals::summary::summary;
use crate::bots::proposals::{asked, kinds, outcome, store as proposals};
use crate::bots::{goals, home, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "bots propose" => return propose(call),
        "bots proposals" => return list(call),
        _ => {}
    }
    if crate::profile::context::window_id().is_some() {
        let message =
            "only a person answers a proposal: run it outside a Mesa window or use the app";
        return Err(Failure::usage(message));
    }
    proposals::expire(call)?;
    let found = proposals::get(call, call.arg("id"))?;
    let bot = store::by_id(&store::list(call)?, &found["bot"])
        .cloned()
        .ok_or_else(|| {
            let message = format!("the bot of proposal {} is gone", call.arg("id"));
            Failure::new("not_found", message)
        })?;
    // The Home's lock first, as a start holds it for seconds and the proposals' is short.
    home::alone(call, name_of(&bot), |bot| match call.name.as_str() {
        "bots apply" => apply(call, bot),
        "bots decline" => decline(call, bot),
        "bots undo" => undo(call, bot),
        _ => ask_again(call, bot),
    })
}

/// `proposal` of `bot` as its card needs it; an open one says whether it is `stale`.
fn shown(call: &Call, bot: &Value, proposal: &Value) -> Result<Value, Failure> {
    let mut shown = named(bot, proposal);
    if proposals::is_open(proposal) {
        shown["stale"] = json!(is_stale(call, bot, proposal)?);
    }
    Ok(shown)
}

/// `proposal` with the name of its bot, `bot`, and what it asks for in words.
pub(crate) fn named(bot: &Value, proposal: &Value) -> Value {
    let mut named = proposal.clone();
    named["bot"] = bot["name"].clone();
    named["summary"] = json!(summary(proposal));
    named
}

/// Says in the open proposal `named` of one of `bots` whether it is `stale`.
pub(crate) fn staled(call: &Call, bots: &[Value], named: &mut Value) -> Result<(), Failure> {
    if let Some(bot) = bots.iter().find(|bot| bot["name"] == named["bot"]) {
        named["stale"] = json!(is_stale(call, bot, named)?);
    }
    Ok(())
}

/// Whether the record changed under `proposal`: it no longer holds its `from`.
fn is_stale(call: &Call, bot: &Value, proposal: &Value) -> Result<bool, Failure> {
    let (from, to) = (&proposal["from"], &proposal["to"]);
    let at = if to.is_null() { from } else { to };
    let kind = proposal["kind"].as_str().unwrap_or_default();
    Ok(kinds::held(call, bot, kind, at)? != *from)
}

fn propose(call: &Call) -> Result<ExitCode, Failure> {
    let crew = Crew::load(call)?;
    let Some(name) = crew.caller_bot() else {
        let message = "only a bot proposes, from its own sessions: change a bot yourself with mesa bots set, goals, milestones, heartbeat or checkins";
        return Err(Failure::usage(message));
    };
    let bot = store::get(call, name)?;
    let reason = goals::line("the reason", call.flag("reason"))?;
    let asked = asked::asked(call, &bot)?;
    let mut proposal = json!({
        "id": "",
        "bot": bot["id"],
        "kind": call.arg("kind"),
        "from": asked.from,
        "to": asked.to,
        "widens": asked.widens,
        "reason": reason,
        "at": "",
        "expiresAt": "",
        "state": "open",
        "session": crate::profile::context::window_id().unwrap_or_default(),
    });
    // Its card and its report name the goal by its text, which the record keeps by id.
    let goals = bot["goals"].as_array().into_iter().flatten();
    let goal = goals
        .into_iter()
        .find(|g| g["id"] == proposal["to"]["goal"]);
    if let Some(text) = goal.filter(|_| call.arg("kind") == "milestones") {
        proposal["goalText"] = text["text"].clone();
    }
    proposals::dated(&mut proposal);
    let proposal = proposals::add(call, proposal)?;
    let shown = shown(call, &bot, &proposal)?;
    let text = format!(
        "{} waits for the person: {}. Nothing changes until they apply it, and their answer comes to you as a report",
        words(&shown["id"]),
        words(&shown["summary"])
    );
    Ok(say_data(call.json, &shown, &text))
}

fn words(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn list(call: &Call) -> Result<ExitCode, Failure> {
    proposals::expire(call)?;
    let crew = Crew::load(call)?;
    let of_bot = match call.one("name").or(crew.caller_bot()) {
        Some(name) => Some(store::get(call, name)?),
        None => None,
    };
    let bots = store::list(call)?;
    let mut rows = Vec::new();
    for proposal in proposals::list_all(call)? {
        let wanted = of_bot.as_ref().is_none_or(|b| b["id"] == proposal["bot"])
            && (proposals::is_open(&proposal) || call.values.given("all"));
        if let Some(bot) = store::by_id(&bots, &proposal["bot"]).filter(|_| wanted) {
            rows.push(shown(call, bot, &proposal)?);
        }
    }
    let lines: Vec<String> = rows
        .iter()
        .map(|p| {
            let mut notes = Vec::new();
            if p["widens"] == true {
                notes.push("asks for --widen");
            }
            if p["stale"] == true {
                notes.push("stale");
            }
            if !proposals::is_open(p) {
                notes.push(words(&p["state"]));
            }
            let notes = match notes.is_empty() {
                true => String::new(),
                false => format!(" ({})", notes.join(", ")),
            };
            format!(
                "{}  {}  {}{notes}\n    {}",
                words(&p["id"]),
                words(&p["bot"]),
                words(&p["summary"]),
                words(&p["reason"])
            )
        })
        .collect();
    let text = match lines.is_empty() {
        true => "no proposals".to_owned(),
        false => lines.join("\n"),
    };
    Ok(say_data(call.json, &json!(rows), &text))
}

/// The proposal `call` names, in `state`, changed by `change` under the file's lock.
fn answered(
    call: &Call,
    state: &str,
    change: impl FnOnce(&mut Value) -> Result<(), Failure>,
) -> Result<Value, Failure> {
    let id = call.arg("id");
    proposals::update(call, |all| {
        let found = all.iter_mut().find(|p| p["id"] == id);
        let found = found.ok_or_else(|| proposals::unknown(id))?;
        if found["state"] != state {
            let message = format!("proposal {id} is {}, not {state}", words(&found["state"]));
            return Err(Failure::usage(message));
        }
        change(found)?;
        Ok(found.clone())
    })
}

fn closed(proposal: &mut Value, state: &str) {
    proposal["state"] = json!(state);
    proposal["answeredAt"] = json!(crate::shared::state::now_iso());
}

/// Ends a setup that waited for `proposal`, tells the bot what became of it, and answers with it, its receipt and what went wrong.
fn said(call: &Call, bot: &Value, proposal: &Value, receipt: bool) -> Result<ExitCode, Failure> {
    if proposal["kind"] == "milestones" && proposal["state"] != "undone" {
        store::update(call, |bots| {
            let bot = bots.iter_mut().find(|b| b["id"] == proposal["bot"]);
            bot.into_iter().for_each(setup_brief::settle);
            Ok(())
        })?;
    }
    // A rename changed it.
    let bots = store::list(call)?;
    let bot = store::by_id(&bots, &proposal["bot"]).unwrap_or(bot);
    let told = outcome::tell(call, proposal).err();
    let (receipt, unkept) = match receipt {
        true => outcome::receipt(call, name_of(bot), proposal),
        false => (Value::Null, None),
    };
    let warning = crate::sessions::start::launch::join_warnings(unkept, told);
    let data = shown(call, bot, proposal)?;
    let text = format!(
        "{} {}: {}",
        words(&data["id"]),
        words(&data["state"]),
        words(&data["summary"])
    );
    Ok(crate::receipts::write::recorded(
        call.json,
        data,
        &text,
        (receipt, warning),
    ))
}

fn apply(call: &Call, bot: &Value) -> Result<ExitCode, Failure> {
    let id = call.arg("id");
    let proposal = answered(call, "open", |proposal| {
        if is_stale(call, bot, proposal)? {
            let message = format!(
                "proposal {id} is stale: {} changed since it was made; decline it, and the bot can propose again",
                name_of(bot)
            );
            return Err(Failure::usage(message).with(json!({"stale": true})));
        }
        if proposal["widens"] == true && !call.values.given("widen") {
            let message = format!(
                "proposal {id} lets {} do more without asking you ({}): pass --widen to agree",
                name_of(bot),
                summary(proposal)
            );
            return Err(Failure::usage(message).with(json!({"widens": true})));
        }
        let kind = words(&proposal["kind"]).to_owned();
        proposal["to"] = kinds::put(call, bot, &kind, &proposal["from"], &proposal["to"])?;
        closed(proposal, "applied");
        Ok(())
    })?;
    said(call, bot, &proposal, true)
}

fn decline(call: &Call, bot: &Value) -> Result<ExitCode, Failure> {
    let reason = call
        .values
        .value("reason")
        .map(|reason| goals::line("the reason", reason))
        .transpose()?;
    let proposal = answered(call, "open", |proposal| {
        if let Some(reason) = reason {
            proposal["answer"] = json!(reason);
        }
        closed(proposal, "declined");
        Ok(())
    })?;
    said(call, bot, &proposal, false)
}

fn undo(call: &Call, bot: &Value) -> Result<ExitCode, Failure> {
    let id = call.arg("id");
    let proposal = answered(call, "applied", |proposal| {
        let (from, to) = (&proposal["from"], &proposal["to"]);
        let kind = words(&proposal["kind"]);
        let at = if to.is_null() { from } else { to };
        if kinds::held(call, bot, kind, at)? != *to {
            let message = format!(
                "{} changed since proposal {id} was applied: there is nothing of it to undo",
                name_of(bot)
            );
            return Err(Failure::usage(message).with(json!({"stale": true})));
        }
        kinds::put(call, bot, kind, to, from)?;
        closed(proposal, "undone");
        Ok(())
    })?;
    said(call, bot, &proposal, true)
}

fn ask_again(call: &Call, bot: &Value) -> Result<ExitCode, Failure> {
    let id = call.arg("id");
    let proposal = answered(call, "expired", |proposal| {
        if is_stale(call, bot, proposal)? {
            let message = format!("proposal {id} is stale: {} changed since", name_of(bot));
            return Err(Failure::usage(message).with(json!({"stale": true})));
        }
        proposal["state"] = json!("open");
        if let Some(proposal) = proposal.as_object_mut() {
            proposal.shift_remove("answeredAt");
        }
        proposals::dated(proposal);
        Ok(())
    })?;
    let data = shown(call, bot, &proposal)?;
    let text = format!("{id} waits for you again: {}", words(&data["summary"]));
    Ok(say_data(call.json, &data, &text))
}
