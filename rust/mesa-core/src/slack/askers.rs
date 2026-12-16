//! `mesa slack askers` and `mesa slack asks`: who besides the person may ask from Slack.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::config_set;
use crate::slack::names::{label, name};
use crate::slack::{settings, tokens};

/// The connected app's settings and its bot token.
fn opened(call: &Call) -> Result<(Value, Option<String>), Failure> {
    let slack = settings::read(call)?.ok_or_else(settings::not_connected)?;
    let tokens = tokens::read(&crate::profile::context::current(call))?;
    Ok((slack, tokens.map(|t| t.bot)))
}

/// `member` as JSON: the id, and the name when Slack gives one.
fn person(bot: Option<&str>, member: &str) -> Value {
    let name = bot.and_then(|bot| name(bot, member).ok().flatten());
    let mut person = json!({"id": member});
    if let Some(name) = name {
        person["name"] = json!(name);
    }
    person
}

fn said(person: &Value) -> String {
    let id = person["id"].as_str().unwrap_or_default();
    label(person["name"].as_str(), id)
}

pub(crate) fn list(call: &Call) -> Result<ExitCode, Failure> {
    let (slack, bot) = opened(call)?;
    let person = |id: &Value| person(bot.as_deref(), id.as_str().unwrap_or_default());
    let me = person(&slack["me"]);
    let askers: Vec<Value> = slack["askers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(person)
        .collect();
    let mut lines = vec![format!("{}, you", said(&me))];
    lines.extend(askers.iter().map(said));
    if slack["asks"] == false {
        lines.push("asks are off: only you can ask".into());
    }
    let data = json!({"me": me, "askers": askers, "asks": slack["asks"]});
    Ok(say_data(call.json, &data, &lines.join("\n")))
}

/// `askers add`, or `remove`.
pub(crate) fn change(call: &Call, add: bool) -> Result<ExitCode, Failure> {
    let member = call.arg("member");
    if !settings::member_id(member) {
        let message = "a Slack member id looks like U012AB3CD: in Slack, open their profile, then Copy member ID";
        return Err(Failure::usage(message));
    }
    let (slack, bot) = opened(call)?;
    if add && slack["me"] == member {
        return Err(Failure::usage("that is you: you can always ask"));
    }
    let person = person(bot.as_deref(), member);
    let changed = settings::asker(&slack, member) != add;
    if changed {
        let mut askers = slack["askers"].as_array().cloned().unwrap_or_default();
        askers.retain(|id| id != member);
        if add {
            askers.push(json!(member));
        }
        config_set::put(call, "slack.askers", Some(json!(askers)))?;
    }
    let text = match add {
        true => format!("{} can ask from Slack", said(&person)),
        false => format!("{} cannot ask from Slack", said(&person)),
    };
    let data = json!({"asker": person, "allowed": add, "changed": changed});
    Ok(say_data(call.json, &data, &text))
}

/// `mesa slack asks on|off`.
pub(crate) fn switch(call: &Call) -> Result<ExitCode, Failure> {
    let on = match call.arg("state") {
        "on" => true,
        "off" => false,
        _ => return Err(Failure::usage("give on or off")),
    };
    settings::read(call)?.ok_or_else(settings::not_connected)?;
    config_set::put(call, "slack.asks", Some(json!(on)))?;
    let text = match on {
        true => "those on the list can ask from Slack",
        false => "only you can ask from Slack",
    };
    Ok(say_data(call.json, &json!({"asks": on}), text))
}
