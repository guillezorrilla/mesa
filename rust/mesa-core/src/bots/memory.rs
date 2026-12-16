//! `mesa bots remember` and `forget`: one dated line added to a bot's memory in its vault note, or
//! one taken out, by the person or by the bot's own sessions.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::bots::note::{self, Change, Recorded};
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

const FACT_CHARS: usize = 500;

fn usage(message: impl Into<String>) -> Failure {
    Failure::new("usage", message)
}

/// The bot named `given`, else the one whose session this runs in; from inside a session, only
/// its own bot's.
pub(crate) fn named(call: &Call, given: Option<&str>) -> Result<String, Failure> {
    let crew = Crew::load(call)?;
    let own = crew.caller_bot();
    let Some(given) = given.or(own) else {
        let message = "name the bot: mesa bots remember <name> \"<fact>\" (only its own sessions leave it out)";
        return Err(usage(message));
    };
    let bot = store::get(call, given)?;
    let name = bot["name"].as_str().unwrap_or_default();
    if crate::profile::context::window_id().is_some() && own != Some(name) {
        let message = format!(
            "only {name}'s own sessions and the person change its memory, readings, reports and items"
        );
        return Err(usage(message));
    }
    Ok(name.to_owned())
}

pub(crate) fn remember(call: &Call) -> Result<ExitCode, Failure> {
    if let Err(refused) = crate::vault::save::writable(call.json) {
        return Ok(refused);
    }
    let (given, fact) = match call.rest("words") {
        [fact] => (None, fact),
        [name, fact] => (Some(name.as_str()), fact),
        _ => {
            return Err(usage(
                "give one fact, in quotes: mesa bots remember <name> \"<fact>\"",
            ));
        }
    };
    let name = named(call, given)?;
    let config = crate::profile::config::opened(call)?;
    let (data, text, recorded) = add(call, &config, &name, fact)?;
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, recorded,
    ))
}

/// `fact` added to the memory of the bot `name`, dated: the line, what is said of it and its receipt.
pub(crate) fn add(
    call: &Call,
    config: &Value,
    name: &str,
    fact: &str,
) -> Result<(Value, String, Recorded), Failure> {
    let fact = crate::vault::save::Redactor::of(config).whole(&crate::vault::daily::one_line(fact));
    let chars = fact.chars().count();
    if fact.is_empty() {
        return Err(usage("the fact is empty"));
    }
    if chars > FACT_CHARS {
        let message =
            format!("a fact has at most {FACT_CHARS} characters, not {chars}: say it shorter");
        return Err(usage(message));
    }
    let day = crate::shared::local_time::today();
    let line = format!("{day}: {fact}");
    let of = Change {
        bot: name,
        renamed: None,
        said: &format!("Bot {name} remembers a fact"),
    };
    let (number, recorded) = note::change(call, config, &of, |body| {
        note::add_memory(body, &line);
        Ok(note::memory(body).len())
    })?;
    let data = json!({"bot": name, "line": number, "memory": line, "note": note::path(name)});
    let text = format!("{name} remembers (line {number}): {line}");
    Ok((data, text, recorded))
}

pub(crate) fn forget(call: &Call) -> Result<ExitCode, Failure> {
    if let Err(refused) = crate::vault::save::writable(call.json) {
        return Ok(refused);
    }
    let name = named(call, Some(call.arg("name")))?;
    let line = call.arg("line");
    let number: usize = line
        .parse()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| usage(format!("a line is a number from 1, not {line}")))?;
    let config = crate::profile::config::opened(call)?;
    let of = Change {
        bot: &name,
        renamed: None,
        said: &format!("Bot {name} forgot a fact"),
    };
    let (gone, recorded) = note::change(call, &config, &of, |body| {
        note::remove_memory(body, number).ok_or_else(|| {
            let message = format!("{name} has no memory line {number}; see mesa bots show {name}");
            Failure::new("not_found", message)
        })
    })?;
    let data = json!({"bot": name, "line": number, "forgot": gone, "note": note::path(&name)});
    let text = format!("{name} forgot: {gone}");
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, recorded,
    ))
}
