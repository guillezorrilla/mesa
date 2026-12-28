//! A Slack thread a bot answers in a session of its own, beside its Home and never in place of it.
//! Which asks go there, how many are awake and when one is closed is slack/asks/threads.rs.

use serde_json::{Value, json};

use super::{Home, STARTING_MS, brief, is_up, opened, unopened, woke_at};
use crate::bots::crew::{self, Crew, workers};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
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
    // A worker of it reports to it, so it stays until that is over.
    if changed(config, bot, found) && !crew.at_work_under(id, &crew::board(call)?) {
        return Ok(None);
    }
    if !is_up(call, found)? {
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

/// What came of the last start of a session whose agent is gone.
enum Start {
    /// It has a conversation to go on with.
    Asked,
    /// It was started just now, and never asked.
    New,
    /// Its agent never got to be asked, so waking it again would do the same.
    Nothing,
}

fn last_start(call: &Call, r: &Value) -> Start {
    let woke = r.as_object().and_then(woke_at);
    let since = woke.or(r["startedAt"].as_str()).unwrap_or_default();
    let after = |e: &Value| e["at"].as_str().is_some_and(|at| at >= since);
    let mut events = r["events"].as_array().into_iter().flatten();
    // A Terminal's prompt can be in its hook log alone.
    let log = crate::profile::context::path_of(call, "events");
    let id = r["id"].as_str().unwrap_or_default();
    let logged = crate::hooks::events::read(log.as_ref(), id).unwrap_or_default();
    let logged = |name: &str| {
        logged
            .iter()
            .any(|e| e["event"] == name && after(&e.clone().into()))
    };
    let new = now_ms() - iso_ms(since).unwrap_or_default() < STARTING_MS;
    let asked = events.any(|e| e["type"] == "send" && after(e)) || logged("UserPromptSubmit");
    // One that ended within a minute of its start, with nothing asked, would end again.
    if r["agentSessionId"].is_string() && (asked || !new && logged("SessionStart")) {
        Start::Asked
    } else if new && woke.is_none() {
        Start::New
    } else {
        Start::Nothing
    }
}

/// Whether `bot` is set otherwise than when its session `r` started.
/// shortcut: a model or effort the person picked in the session reads as a change too; keep what it
/// started with on the record if that is missed.
fn changed(config: &Value, bot: &Value, r: &Value) -> bool {
    r["project"] != bot["project"].as_str().unwrap_or(GENERAL)
        || ["agent", "model", "effort"]
            .iter()
            .any(|key| bot[key] != r[key])
        || r["permissionMode"] != workers::permission(bot)
        || brief::purpose_changed(config, bot, r["goal"].as_str().unwrap_or_default())
}
