//! `mesa bots set`: the fields of a bot changed, all or none, its note and its sessions with them.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::command::{shown, taken, words};
use crate::bots::crew::{self, Crew};
use crate::bots::note::{self, Change, Recorded};
use crate::bots::record::fields;
use crate::bots::{projects, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// Where the bot `name` is in `bots`, and its record with `pairs` put in and checked.
pub(crate) fn changed(
    call: &Call,
    bots: &[Value],
    name: &str,
    pairs: &[(&str, &str)],
) -> Result<(usize, Value), Failure> {
    let at = store::position(bots, name).ok_or_else(|| store::unknown(name))?;
    let mut next = bots[at].clone();
    for (key, value) in pairs.iter().filter(|(key, _)| *key != "purpose") {
        if *key == "advisorMode" && bots[at].get("advisorMode").is_none() {
            return Err(Failure::usage("only a session advisor has an advisorMode"));
        }
        fields::put(&mut next, key, value)?;
    }
    projects::settle(&mut next);
    let now = words(&next["name"]);
    if store::position(bots, &now).is_some_and(|other| other != at) {
        return Err(taken(&now));
    }
    crate::bots::advisor::link::checked(&mut next, bots)?;
    if pairs.iter().any(|(key, _)| *key == "passTo") {
        crate::bots::passes::picked(&mut next, bots)?;
    }
    // A Skill it has was there when it got it: the company's may be switched off or taken out since.
    let had = bots[at]["skills"].as_array().cloned().unwrap_or_default();
    let mut tried = next.clone();
    if let Some(skills) = tried["skills"].as_array_mut() {
        skills.retain(|skill| !had.contains(skill));
    }
    fields::check(call, &tried)?;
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
pub(crate) fn check(call: &Call) -> Result<ExitCode, Failure> {
    let pairs = fields::pairs(call.rest("pairs"))?;
    let config = crate::profile::config::opened(call)?;
    if let Some((_, text)) = pairs.iter().find(|(key, _)| *key == "purpose") {
        note::checked_purpose(&config, text)?;
    }
    let bots = store::list(call)?;
    let (at, next) = changed(call, &bots, call.arg("name"), &pairs)?;
    if next["name"] != bots[at]["name"] {
        note::refuse_taken(&config, &words(&next["name"]))?;
    }
    let crew = Crew::load(call)?;
    let live = crew.live(bots[at]["name"].as_str().unwrap_or_default());
    let keep = if pairs.iter().any(|(key, _)| *key == "permissionMode") {
        crate::bots::crew::workers::keep_theirs(
            &live,
            crate::bots::crew::workers::permission(&next),
        )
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

pub(crate) fn set(call: &Call) -> Result<ExitCode, Failure> {
    let pairs = fields::pairs(call.rest("pairs"))?;
    crew::refuse_from_a_bot(&Crew::load(call)?, "changing a bot")?;
    let widen = call.values.given("widen");
    let (data, text, recorded) = changed_to(call, call.arg("name"), &pairs, widen)?;
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, recorded,
    ))
}

/// `pairs` put in the bot `name`, for a caller that holds its Home: the bot as it is then, what is
/// said of it and the receipt of its note. One that widens what it may do needs `widen`.
pub(crate) fn changed_to(
    call: &Call,
    name: &str,
    pairs: &[(&str, &str)],
    widen: bool,
) -> Result<(Value, String, Recorded), Failure> {
    let config = crate::profile::config::opened(call)?;
    let crew = Crew::load(call)?;
    let purpose = pairs
        .iter()
        .find(|(key, _)| *key == "purpose")
        .map(|(_, text)| note::checked_purpose(&config, text))
        .transpose()?;
    // shortcut: a full disk between the note and bots.yaml keeps the note's half, put it back
    // when that is ever seen.
    let (before, bot, recorded) = store::update(call, |bots| {
        let (at, next) = changed(call, bots, name, pairs)?;
        let (was, now) = (words(&bots[at]["name"]), words(&next["name"]));
        let widened = fields::widened(&bots[at], &next);
        if !widened.is_empty() && !widen {
            let message = format!(
                "this lets {was} do more without asking you ({}): pass --widen to agree",
                widened.join(", ")
            );
            return Err(Failure::usage(message).with(json!({"widens": widened})));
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
                    note::text::set_purpose(body, purpose);
                }
                Ok(())
            })?;
        }
        let before = std::mem::replace(&mut bots[at], next.clone());
        for advised in bots.iter_mut().filter(|bot| bot["advisor"] == was.as_str()) {
            advised["advisor"] = next["name"].clone();
        }
        Ok((before, next, recorded))
    })?;
    let was = words(&before["name"]);
    let name = words(&bot["name"]);
    if name != was {
        crew::rename(&crew::sessions(call), &crew, &was, &name)?;
        crate::bots::advisor::store::rename(call, &was, &name)?;
    }
    if pairs
        .iter()
        .any(|(key, _)| ["name", "project"].contains(key))
    {
        crate::automations::rules::follow_bot(call, &was, &bot)?;
    }
    if pairs.iter().any(|(key, _)| *key == "advisor") && bot.get("advisor").is_none() {
        crate::bots::advisor::review::hold::let_go_of_bot(call, &name)?;
    }
    let keys: Vec<&str> = pairs.iter().map(|(key, _)| *key).collect();
    crate::bots::asks::settings::start_again(call, &before, &bot, &keys)?;
    let stopped = match ["project", "otherProjects", "onlyProjects"]
        .iter()
        .any(|key| keys.contains(key))
    {
        true => projects::stopped(&bot, &crate::automations::rules::of_bot(call, &name)?),
        false => Vec::new(),
    };
    let keep = if pairs.iter().any(|(key, _)| *key == "permissionMode") {
        let mode = crate::bots::crew::workers::permission(&bot);
        // Read again: a session may have started since.
        crate::bots::crew::workers::change_mode(call, &Crew::load(call)?.live(&name), mode)
    } else {
        Vec::new()
    };
    let bot_advisor = bot["advisor"].as_str().map(str::to_owned);
    let (agent, checks) = (words(&bot["agent"]), bot["advisorChecks"].clone());
    let mut data = shown(&config, bot)?;
    let changes = changes(pairs, &keep);
    let next = changes.iter().any(|c| c["applies"] == fields::NEXT);
    data["applies"] = json!(if next { fields::NEXT } else { fields::NOW });
    let linked = pairs
        .iter()
        .any(|(key, _)| ["advisor", "advisorChecks", "agent"].contains(key));
    let unheld = bot_advisor.filter(|_| linked).and_then(|name| {
        let advisor = crate::bots::advisor::link::named(call, &name).ok()?;
        let own = crate::bots::advisor::mode::assignment("bot", &advisor, &checks);
        crate::bots::advisor::link::unheld(&agent, &own)
    });
    let mut text: Vec<String> = changes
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
    if !stopped.is_empty() {
        let names = stopped.join(", ");
        text.push(format!(
            "note: these rules are for another project and no longer run: {names}"
        ));
        data["stopped"] = json!(stopped);
    }
    if let Some(unheld) = unheld {
        text.push(format!("note: {unheld}"));
        data["unheld"] = json!(unheld);
    }
    Ok((data, text.join("\n"), recorded))
}
