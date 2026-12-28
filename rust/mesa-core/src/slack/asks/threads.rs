//! The sessions a bot answers Slack in, one for each thread (bots/home/thread.rs). At most `AWAKE` of
//! a bot are awake at once, and one not used for `UNUSED_MS` is closed: it sleeps, its conversation
//! kept, until the next ask in its thread wakes it. Only the listener opens and closes them, one
//! at a time, so nothing here takes a lock.

use std::path::Path;

use serde_json::{Value, json};

use crate::automations::to_bot;
use crate::bots::crew::{self, Crew};
use crate::bots::home::thread::Thread;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::end::stop::put_to_sleep;
use crate::sessions::input::send::waiting;
use crate::shared::formats::js_json::truthy;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::now_ms;
use crate::slack::asks;
use crate::slack::mentions::thread;
use crate::slack::people::names::label;

const AWAKE: usize = 3;
const UNUSED_MS: i64 = 3 * 24 * 60 * 60 * 1000;

/// The thread of `mention` as a session's record keeps it.
pub(crate) fn at(mention: &Value) -> Value {
    json!({"channel": mention["channel"], "thread": thread(mention)})
}

/// The thread of `mention`, its session named for who asks and never by what they say.
pub(crate) fn of(mention: &Value) -> Thread {
    let user = mention["user"].as_str().unwrap_or_default();
    Thread {
        at: at(mention),
        name: format!("Slack: {}", label(mention["name"].as_str(), user)),
    }
}

/// The bot of `bots` that answers in the thread of `mention` already: the last one asked there, else,
/// as asks are kept for a while only, the one of a session of that thread.
pub(crate) fn answers<'a>(
    call: &Call,
    file: &Path,
    bots: &'a [Value],
    mention: &Value,
) -> Result<Option<&'a Value>, Failure> {
    let here = at(mention);
    let earlier = asks::all(file).into_iter().rev();
    let asked = earlier
        .filter(|m| m["id"] != mention["id"] && at(m) == here)
        .find_map(|m| store::by_id(bots, &m["ask"]["bot"]["id"]));
    if asked.is_some() {
        return Ok(asked);
    }
    let crew = Crew::load(call)?;
    let own = crew
        .records()
        .filter(|r| r["slack"] == here && !truthy(&r["endedAt"]));
    let used = |r: &&Value| {
        let mut events = r["events"].as_array().into_iter().flatten().rev();
        let sent = events.find(|e| e["type"] == "send");
        let at = sent.map_or(&r["startedAt"], |e| &e["at"]);
        at.as_str().map(str::to_owned)
    };
    Ok(own
        .max_by_key(used)
        .and_then(|r| bots.iter().find(|bot| bot["name"] == r["bot"])))
}

/// What tells whether a thread's session may sleep now.
struct Look {
    rows: Vec<Value>,
    crew: Crew,
    /// The threads with an ask queued or being answered.
    asked: Vec<Value>,
    threshold: f64,
}

impl Look {
    fn new(call: &Call, file: &Path) -> Result<Look, Failure> {
        let open = asks::in_state(file, &[asks::QUEUED, asks::SENT]);
        Ok(Look {
            rows: crew::board(call)?,
            // After the board, which writes what it saw to the records.
            crew: Crew::load(call)?,
            asked: open.iter().map(at).collect(),
            threshold: to_bot::threshold(call)?,
        })
    }

    /// The session of those that are awake and `among` which is idle longest, and for `ms` or more.
    fn idle_longest(&self, ms: i64, among: impl Fn(&Value) -> bool) -> Option<&Value> {
        let before = now_ms() - ms;
        let idle = awake(&self.crew).filter(|r| among(r));
        idle.filter_map(|r| Some((self.idle_since(r)?, r)))
            .filter(|(since, _)| *since <= before)
            .min_by_key(|(since, _)| *since)
            .map(|(_, r)| r)
    }

    fn row(&self, r: &Value) -> Option<&Value> {
        self.rows.iter().find(|row| row["id"] == r["id"])
    }

    /// Since when the session `r` is idle, in ms; none while it, or one it started, works or waits
    /// on the person, and for one with no conversation to wake.
    fn idle_since(&self, r: &Value) -> Option<i64> {
        let row = self.row(r)?;
        // One whose turn failed or whose window is gone rests too, and starts well when it is woken.
        let over = ["failed", "done"]
            .iter()
            .any(|s| row["lastState"]["state"] == **s)
            && !to_bot::just_asked(r, row);
        if self.asked.contains(&r["slack"])
            || !truthy(&r["agentSessionId"])
            || !over && to_bot::busy(r, Some(row), self.threshold).is_some()
            || self.crew.at_work_under(r["id"].as_str()?, &self.rows)
        {
            return None;
        }
        iso_ms(row["lastState"]["at"].as_str()?)
    }

    /// Whether the session `r`, idle in this look, sleeps now.
    fn closed(&self, call: &Call, r: &Value) -> bool {
        let state = self.row(r).map_or(&Value::Null, |row| &row["lastState"]);
        let dir = crew::sessions(call);
        let id = r["id"].as_str().unwrap_or_default();
        put_to_sleep(call, &dir, id, |now| unused(now, &state["at"])).unwrap_or_else(|why| {
            eprintln!("{why}");
            false
        })
    }
}

/// Whether the record `now` may still sleep, its session seen idle since `idle`: nothing was sent
/// to it since, a prompt whose turn has not started yet included.
fn unused(now: &Value, idle: &Value) -> bool {
    let ms = |at: &Value| at.as_str().and_then(iso_ms);
    let events = now["events"].as_array().into_iter().flatten();
    let sent = events.filter(|e| e["type"] == "send");
    !truthy(&now["endedAt"])
        && now.get("sleeping").is_none()
        && now["lastState"]["state"] != "working"
        && !waiting(now)
        && sent.filter_map(|e| ms(&e["at"])).max() <= ms(idle)
}

/// The thread sessions of `crew` that are awake.
fn awake(crew: &Crew) -> impl Iterator<Item = &Value> {
    crew.records().filter(|r| {
        r.get("slack").is_some() && !truthy(&r["endedAt"]) && r.get("sleeping").is_none()
    })
}

/// Whether the session of `thread` has a place among those of `bot` that are awake, made by putting
/// the longest idle to sleep when there is none left.
pub(crate) fn room(call: &Call, file: &Path, bot: &str, thread: &Thread) -> Result<bool, Failure> {
    let mut crew = Crew::load(call)?;
    let mut tried: Vec<Value> = Vec::new();
    loop {
        let mut own = Vec::new();
        for r in awake(&crew).filter(|r| r["bot"] == bot) {
            // One whose agent is gone runs nothing, so it takes no place.
            if crate::bots::home::is_up(call, r)? {
                own.push(r);
            }
        }
        if own.len() < AWAKE || own.iter().any(|r| r["slack"] == thread.at) {
            return Ok(true);
        }
        // Looked at again for each: a sleep takes seconds, in which another can be asked.
        let look = Look::new(call, file)?;
        let among = |r: &Value| own.iter().any(|o| o["id"] == r["id"]) && !tried.contains(&r["id"]);
        let Some(idle) = look.idle_longest(0, among) else {
            return Ok(false);
        };
        look.closed(call, idle);
        tried.push(idle["id"].clone());
        crew = Crew::load(call)?;
    }
}

/// Closes each thread's session that nobody used for three days.
pub(crate) fn close_unused(call: &Call, file: &Path) -> Result<(), Failure> {
    if awake(&Crew::load(call)?).next().is_none() {
        return Ok(());
    }
    let mut tried: Vec<Value> = Vec::new();
    loop {
        let look = Look::new(call, file)?;
        let Some(idle) = look.idle_longest(UNUSED_MS, |r| !tried.contains(&r["id"])) else {
            return Ok(());
        };
        look.closed(call, idle);
        tried.push(idle["id"].clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_sent_to_since_it_was_seen_idle_does_not_sleep() {
        let idle = json!("2026-01-01T10:00:05.000Z");
        let sent = |at: &str| {
            json!({"lastState": {"state": "idle"}, "events": [
                {"type": "send", "at": "2026-01-01T10:00:00.000Z"}, {"type": "send", "at": at}]})
        };
        assert!(unused(&sent("2026-01-01T10:00:04.000Z"), &idle));
        assert!(!unused(&sent("2026-01-01T10:00:06.000Z"), &idle));
        assert!(unused(&json!({"events": []}), &idle));
        for state in ["working", "waiting-question"] {
            assert!(!unused(&json!({"lastState": {"state": state}}), &idle));
        }
    }
}
