//! `mesa bots pins`: the bots that come first in every list of them, in the person's order.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::{crew, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// The place of `bot` in a list: the pinned first, by their `pin`.
pub(crate) fn place(bot: &Value) -> u64 {
    bot["pin"].as_u64().unwrap_or(u64::MAX)
}

/// Where each of `names` is in `bots`, each once.
fn named(bots: &[Value], names: &[&str]) -> Result<Vec<usize>, Failure> {
    let mut at = Vec::new();
    for name in names {
        let found = store::position(bots, name).ok_or_else(|| store::unknown(name))?;
        if !at.contains(&found) {
            at.push(found);
        }
    }
    Ok(at)
}

/// Pins `names` in their order, and no other bot.
fn pin(bots: &mut [Value], names: &[&str]) -> Result<(), Failure> {
    let pinned = named(bots, names)?;
    for (at, bot) in bots.iter_mut().enumerate() {
        let Some(record) = bot.as_object_mut() else {
            continue;
        };
        match pinned.iter().position(|p| *p == at) {
            Some(place) => {
                record.insert("pin".into(), json!(place + 1));
            }
            None => {
                record.shift_remove("pin");
            }
        }
    }
    Ok(())
}

pub(crate) fn pins(call: &Call) -> Result<ExitCode, Failure> {
    let names: Vec<&str> = call.rest("names").iter().map(String::as_str).collect();
    let none = call.values.given("none");
    if none && !names.is_empty() {
        return Err(Failure::usage("give --none or the bots to pin, not both"));
    }
    if none || !names.is_empty() {
        crew::refuse_from_a_bot(&crew::Crew::load(call)?, "pinning a bot")?;
        store::update(call, |bots| pin(bots, &names))?;
    }
    let bots = store::list(call)?;
    let pinned: Vec<&str> = bots
        .iter()
        .filter(|bot| bot.get("pin").is_some())
        .filter_map(|bot| bot["name"].as_str())
        .collect();
    let text = match pinned.is_empty() {
        true => "no bot is pinned".to_owned(),
        false => pinned.join("\n"),
    };
    Ok(say_data(call.json, &json!({"pinned": pinned}), &text))
}
