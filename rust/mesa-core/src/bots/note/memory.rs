//! `mesa bots remember`, `forget` and `memory edit`: one dated line added to a bot's memory in its
//! vault note, taken out or changed, by the person or by the bot's own sessions.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::bots::memory::changes::{self, Step};
use crate::bots::memory::log;
use crate::bots::note::{self, Change, Recorded, text};
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(crate) const FACT_CHARS: usize = 500;

/// The bot named `given`, else the one whose session this runs in; from inside a session, only
/// its own bot's.
pub(crate) fn named(call: &Call, given: Option<&str>) -> Result<String, Failure> {
    let crew = Crew::load(call)?;
    let own = crew.caller_bot();
    let Some(given) = given.or(own) else {
        let message = "name the bot: mesa bots remember <name> \"<fact>\" (only its own sessions leave it out)";
        return Err(Failure::usage(message));
    };
    let bot = store::get(call, given)?;
    let name = bot["name"].as_str().unwrap_or_default();
    if crate::profile::context::window_id().is_some() && own != Some(name) {
        let message = format!(
            "only {name}'s own sessions and the person change its memory, readings, reports and items"
        );
        return Err(Failure::usage(message));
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
            return Err(Failure::usage(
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
    let line = text::dated(&checked(config, fact)?);
    let owner = store::get(call, name)?;
    let of = Change {
        bot: name,
        renamed: None,
        said: &format!("Bot {name} remembers a fact"),
    };
    let edit = |body: &mut String| {
        text::add_memory(body, &line);
        Ok(text::memory(body).len())
    };
    let (number, recorded) = note::change_then(call, config, &of, edit, |number| {
        let change = json!({"how": "added", "by": by(), "took": [], "gave": [line]});
        log::add(call, &owner, change)?;
        Ok(number)
    })?;
    let data = json!({"bot": name, "line": number, "memory": line, "note": note::path(name)});
    let text = format!("{name} remembers (line {number}): {line}");
    Ok((data, text, recorded))
}

/// `fact` as the memory keeps it, on one line and redacted, or why it cannot.
fn checked(config: &Value, fact: &str) -> Result<String, Failure> {
    let fact = crate::vault::save::Redactor::of(config)
        .whole(&crate::shared::text::one_line::one_line(fact));
    let chars = fact.chars().count();
    if fact.is_empty() {
        return Err(Failure::usage("the fact is empty"));
    }
    if chars > FACT_CHARS {
        let message =
            format!("a fact has at most {FACT_CHARS} characters, not {chars}: say it shorter");
        return Err(Failure::usage(message));
    }
    Ok(fact)
}

/// Who changes a memory: `named` lets only the person and the bot's own sessions.
fn by() -> &'static str {
    match crate::profile::context::window_id() {
        Some(_) => "bot",
        None => "person",
    }
}

/// The line that the call's `line` numbers taken out of the memory, with what `to` makes of it in
/// its place, and kept for Undo: its number, the line as it was and the id of the change.
fn changed(
    call: &Call,
    config: &Value,
    bot: &Value,
    (how, said): (&'static str, &str),
    to: impl FnOnce(&str) -> Option<String>,
) -> Result<(usize, String, Option<String>, Recorded), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let line = call.arg("line");
    let number: usize = line
        .parse()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| Failure::usage(format!("a line is a number from 1, not {line}")))?;
    let of = Change {
        bot: name,
        renamed: None,
        said,
    };
    let edit = |body: &mut String| {
        let lines = changes::lines(body);
        let old = lines.get(number - 1).ok_or_else(|| {
            let message = format!("{name} has no memory line {number}; see mesa bots show {name}");
            Failure::new("not_found", message)
        })?;
        if call.values.value("was").is_some_and(|was| was != old) {
            let message =
                format!("{name}'s memory changed meanwhile: line {number} is another now");
            return Err(Failure::usage(message));
        }
        let gave = to(old);
        if gave.as_ref() == Some(old) {
            return Ok((old.clone(), None));
        }
        // Of two lines that say the same, the first goes, whichever was named.
        let step = Step {
            how,
            took: vec![old.clone()],
            gave,
            by: None,
        };
        let (took, gave) = changes::apply(body, &[step]);
        let change = json!({"how": how, "by": by(), "took": took, "gave": gave});
        Ok((old.clone(), Some(change)))
    };
    let ((gone, id), recorded) = note::change_then(call, config, &of, edit, |(gone, change)| {
        let id = change
            .map(|change| log::add(call, bot, change))
            .transpose()?;
        Ok((gone, id))
    })?;
    Ok((number, gone, id, recorded))
}

pub(crate) fn forget(call: &Call) -> Result<ExitCode, Failure> {
    if let Err(refused) = crate::vault::save::writable(call.json) {
        return Ok(refused);
    }
    let name = named(call, Some(call.arg("name")))?;
    let config = crate::profile::config::opened(call)?;
    let bot = store::get(call, &name)?;
    let said = format!("Bot {name} forgot a fact");
    let (number, gone, change, recorded) =
        changed(call, &config, &bot, ("removed", &said), |_| None)?;
    let gone = gone.lines().next().unwrap_or_default();
    let data = json!({"bot": name, "line": number, "forgot": gone, "note": note::path(&name),
        "change": change});
    let text = format!("{name} forgot: {gone}");
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, recorded,
    ))
}

/// `mesa bots memory edit`: a line says something else, with its date and what is under it kept.
pub(crate) fn edit(
    call: &Call,
    config: &Value,
    bot: &Value,
) -> Result<(String, Recorded), Failure> {
    let fact = checked(config, call.arg("text"))?;
    let name = bot["name"].as_str().unwrap_or_default();
    let said = format!("Changed a fact bot {name} remembers");
    let to = |old: &str| {
        let (first, more) = old.split_once('\n').unwrap_or((old, ""));
        let mut line = match text::parts(first).0 {
            Some(day) => format!("{day}: {}", text::fact(&fact)),
            None => fact.clone(),
        };
        if !more.is_empty() {
            line.push_str(&format!("\n{more}"));
        }
        Some(line)
    };
    let (number, _, _, recorded) = changed(call, config, bot, ("edited", &said), to)?;
    Ok((
        format!("changed line {number} of {name}'s memory"),
        recorded,
    ))
}
