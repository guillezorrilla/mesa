//! `mesa bots fresh`: a new Home with the bot brief in place of the one there is, which is archived
//! with its transcript.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::bots::{home, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};

pub(crate) fn fresh(call: &Call, bot: &Value) -> Result<ExitCode, Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let crew = Crew::load(call)?;
    let old = crew.home(name).and_then(|h| h["id"].as_str());
    if !call.values.given("stop")
        && let Some(why) = busy(call, bot, old)?
    {
        let message = format!("{name} {why}: wait for it, or pass --stop");
        return Err(Failure::usage(message));
    }
    if let Some(old) = old {
        crate::sessions::ops::archived(call, old)?;
    }
    let config = crate::profile::config::opened(call)?;
    let new = home::start(call, config, bot, None)?;
    let id = new.record["id"].as_str().unwrap_or_default();
    let mut data = json!({"bot": name, "session": id, "archived": old});
    let mut said = format!("{name} starts fresh in session {id}");
    let mut warning = new.warning;
    if let Some(old) = old {
        said.push_str(&format!("; {old} is archived with its transcript"));
        // Its workers report to the Home that follows it, as after a handoff.
        let followed = crate::sessions::record::store::edit(&crew::sessions(call), id, |r| {
            r.insert("handoffFrom".into(), json!(old));
            true
        });
        if followed.is_none() {
            let lost =
                format!("workers of {old} do not report to {id}: its record was not written");
            warning = crate::sessions::start::launch::join_warnings(warning, Some(lost));
        }
    }
    add_warning(&mut data, &mut said, warning);
    Ok(say_data(call.json, &data, &said))
}

/// Why the Home `old` of `bot` is not to be left now, if anything.
fn busy(call: &Call, bot: &Value, old: Option<&str>) -> Result<Option<&'static str>, Failure> {
    if bot["paused"]["waiting"]
        .as_array()
        .is_some_and(|w| !w.is_empty())
    {
        return Ok(Some("is paused with messages waiting"));
    }
    let invalid = |message: String| Failure::new("invalid_config", message);
    let queue = crate::phone::answer::queue_file(call).map_err(invalid)?;
    let queued = crate::sessions::input::queue::all(&queue).map_err(invalid)?;
    if old.is_some_and(|old| queued.iter().any(|m| m["session"] == old)) {
        return Ok(Some("has messages queued from the phone"));
    }
    let terminal = crate::sessions::input::queue::terminal(call);
    let queued = crate::sessions::input::queue::all(&terminal).map_err(invalid)?;
    if old.is_some_and(|old| queued.iter().any(|m| m["session"] == old)) {
        return Ok(Some("has messages queued for its next turn"));
    }
    // Its pause ended the turn, which Claude Code logs nothing of.
    if store::is_paused(bot) {
        return Ok(None);
    }
    let rows = crew::board(call)?;
    let row = old.and_then(|old| rows.iter().find(|r| r["id"] == old));
    let in_turn = row
        .and_then(Value::as_object)
        .is_some_and(crate::sessions::host::controls::in_turn);
    Ok(in_turn.then_some("is in the middle of a turn"))
}
