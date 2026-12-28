//! A Slack thread a bot answers in a session of its own, beside its Home and never in place of it.
//! Which asks go there, how many are awake and when one is closed is slack/asks/threads.rs.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{Home, STARTING_MS, brief, is_up, opened, unopened, woke_at};
use crate::bots::crew::{self, Crew, workers};
use crate::bots::proposals;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::reports::ledger;
use crate::sessions::record::store;
use crate::sessions::start::launch::GENERAL;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::now_ms;

/// The thread as the session's record keeps it under `slack`, and the name its session gets.
pub(crate) struct Thread {
    pub at: Value,
    pub name: String,
}

/// The session `found` of a thread of `bot` open again; none when a new one is to take its place.
pub(super) fn again(
    call: &Call,
    config: &Value,
    bot: &Value,
    crew: &Crew,
    found: &Value,
) -> Result<Option<Home>, Failure> {
    let id = found["id"].as_str().unwrap_or_default();
    let dir = crew::sessions(call);
    // What a worker of it or the person still has to tell it would be lost with it.
    if changed(config, bot, found)
        && !crew.at_work_under(id, &crew::board(call)?)
        // What cannot be read may be owed to it.
        && !awaited(call, config, crew, id).unwrap_or(true)
    {
        return Ok(None);
    }
    let up = is_up(call, found)?;
    if !up {
        match last_start(call, found) {
            Start::Asked => {}
            Start::Nothing => return Ok(None),
            // Its next ask starts another: this one would only start agents that end, one a second.
            Start::New => {
                crate::bots::record::remove::stop(call, found)?;
                return Err(Failure::internal(format!(
                    "session {id} ended before it took the ask"
                )));
            }
        }
    }
    if (!up || found.get("sleeping").is_some()) && forgotten(found) {
        return Ok(None);
    }
    if !up {
        // Its window is gone, as after a restart of the Mac, and its conversation goes on: there is
        // no agent to quit, and what is queued for it waits for the one that wakes.
        let at = crate::shared::state::now_iso();
        store::edit(&dir, id, |r| {
            r.insert("sleeping".into(), json!({"at": at}));
            true
        })
        .ok_or_else(unopened)?;
    }
    let now = store::get(&dir, id).ok_or_else(unopened)?;
    match opened(call, config.clone(), &now.into()) {
        // Its folder, its project or its conversation is gone for good, and it still sleeps.
        Err(failure)
            if ["not_found", "usage"].contains(&failure.code)
                && store::get(&dir, id).is_some_and(|r| r.contains_key("sleeping")) =>
        {
            Ok(None)
        }
        home => home.map(Some),
    }
}

/// Whether something is still to reach session `id`: a question or a report of a worker, or the
/// person's answer to a proposal or a gate of its own.
fn awaited(call: &Call, config: &Value, crew: &Crew, id: &str) -> Result<bool, Failure> {
    let path = |key: &str| PathBuf::from(crate::profile::context::path_of(call, key));
    let file = path("reports");
    let unread = || Failure::internal(format!("{} does not read", file.display()));
    let its = |of: &Value| of.as_str().is_some_and(|of| crew.heir(of) == id);
    // Collected as `mesa reports` does: with the app closed nothing else has.
    let records = ledger::reporting_records(&path("sessions")).ok_or_else(unread)?;
    let hold = config["sessions"]["reportHoldSeconds"].as_f64();
    // With child reports off nothing collects or delivers them.
    let (pending, state) = if config["sessions"]["childReports"] == true {
        let events = path("events");
        crate::reports::delivery::collect_all(&file, &events, &records, hold.unwrap_or(0.0))
            .ok_or_else(unread)?
            .map_err(|why| Failure::new("invalid_config", why))?
    } else {
        let state = ledger::read(&file)
            .ok_or_else(unread)?
            .map_err(|why| Failure::new("invalid_config", why))?;
        (Vec::new(), state.unwrap_or_default())
    };
    if pending.iter().any(|r| its(&r["parent"]))
        || ledger::open_questions(&state).any(|q| its(&q["parent"]))
        || proposals::store::open(call)?
            .iter()
            .any(|p| its(&p["session"]))
    {
        return Ok(true);
    }
    let ((_, gates), _) = crate::tasks::commands::look(call, &crate::bots::items::file(call))?;
    let mut open = gates.iter().filter(|g| g.get("resolvedAt").is_none());
    Ok(open.any(|g| its(&g["by"])))
}

/// Whether the agent's own record of the conversation of `r` is gone: woken, it would start as one
/// that never read its brief.
fn forgotten(r: &Value) -> bool {
    let id = r["agentSessionId"].as_str().unwrap_or_default();
    let agent = r["agent"].as_str().unwrap_or_default();
    !id.is_empty() && crate::usage::readers::transcript(agent, id) == Some(None)
}

/// What came of the last start of a session whose agent is gone.
enum Start {
    /// It has a conversation to go on with.
    Asked,
    /// It was started just now, and never asked.
    New,
    /// Its agent never took a prompt, so waking it again would do the same.
    Nothing,
}

fn last_start(call: &Call, r: &Value) -> Start {
    let woke = r.as_object().and_then(woke_at);
    let since = woke.or(r["startedAt"].as_str()).unwrap_or_default();
    let after = |at: &Value| at.as_str().is_some_and(|at| at >= since);
    let mut events = r["events"].as_array().into_iter().flatten();
    let sent = events.any(|e| e["type"] == "send" && after(&e["at"]));
    // A Chat's host takes a prompt before its agent does, so only the agent's own word counts.
    let log = crate::profile::context::path_of(call, "events");
    let id = r["id"].as_str().unwrap_or_default();
    let logged = crate::hooks::events::read(log.as_ref(), id).unwrap_or_default();
    let took = logged
        .iter()
        .any(|e| (e["event"] == "UserPromptSubmit" || e["event"] == "Stop") && after(&e["at"]));
    // The turn of its brief is no ask: it ended within a minute, and so would the next.
    if woke.is_none() && !sent && now_ms() - iso_ms(since).unwrap_or_default() < STARTING_MS {
        Start::New
    } else if took && r["agentSessionId"].is_string() {
        Start::Asked
    } else {
        Start::Nothing
    }
}

/// Whether `bot` is set otherwise than when its session `r` started.
/// shortcut: a model or effort the person picked in the session reads as a change too; keep what it
/// started with on the record if that is missed.
fn changed(config: &Value, bot: &Value, r: &Value) -> bool {
    r["project"] != bot["project"].as_str().unwrap_or(GENERAL)
        || ["agent", "model", "effort", "skills"]
            .iter()
            .any(|key| bot[key] != r[key])
        || r["permissionMode"] != workers::permission(bot)
        || brief::purpose_changed(config, bot, r["goal"].as_str().unwrap_or_default())
}
