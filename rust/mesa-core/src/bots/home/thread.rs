//! A Slack thread a bot answers in a session of its own, beside its Home and never in place of it.
//! Which asks go there, how many are awake and when one is closed is slack/asks/threads.rs.

use serde_json::{Map, Value, json};

use super::{Home, STARTING_MS, brief, is_up, opened, unopened, woke_at};
use crate::bots::crew::{self, Crew, workers};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::record::store;
use crate::sessions::start::launch::GENERAL;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::now_ms;
use crate::shared::text::redact;

/// What makes a bot's session no Home, as its record keeps it: the key, its value (a Slack thread
/// under `slack`, or `botChat` for a separate chat, chats.rs), and the name its session gets.
pub(crate) struct Thread {
    pub key: &'static str,
    pub at: Value,
    pub name: String,
    /// What else its record keeps, such as the ticket it is about.
    pub also: Map<String, Value>,
    /// Where it runs, when not in the bot's own worktree: work the person handed over (work.rs).
    pub folder: Option<Folder>,
}

/// A worktree a chat holds, and the project it is of.
pub(crate) struct Folder {
    pub project: String,
    pub worktree: Value,
}

impl Thread {
    /// A separate chat, yet with no name.
    pub(super) fn separate() -> Thread {
        Thread {
            key: "botChat",
            at: json!(true),
            name: String::new(),
            also: Map::new(),
            folder: None,
        }
    }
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
    // The answer to what it asked the person goes to the Home then (Crew::asker).
    let up = is_up(call, found)?;
    if (changed(config, bot, found) || runs_behind(bot, found, up)) && !crew.open_under(id) {
        return Ok(None);
    }
    let events = crate::profile::context::path_of(call, "events");
    // A log that does not read says nothing against it.
    let logged = crate::hooks::events::read(events.as_ref(), id).unwrap_or_default();
    if !up {
        match last_start(found, &logged) {
            Start::Fine => {}
            Start::Untaken => return Ok(None),
            // Opened again now, it would start agents that end, one a second.
            Start::Short => {
                if found.as_object().and_then(woke_at).is_none() {
                    crate::bots::record::remove::stop(call, found)?;
                }
                return Err(Failure::internal(format!(
                    "session {id} ended before it took the ask"
                )));
            }
        }
    }
    if (!up || found.get("sleeping").is_some()) && forgotten(found, &logged) {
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

/// Whether the file its agent's own hooks said holds the conversation of `r` is gone. The caller may
/// run with another `CLAUDE_CONFIG_DIR`, so it is never looked for: with none logged it is there.
fn forgotten(r: &Value, logged: &[Map<String, Value>]) -> bool {
    let said = logged.iter().rev().filter_map(|e| e.get("payload"));
    let path = said
        .filter(|said| said["session_id"] == r["agentSessionId"])
        .find_map(|said| said["transcript_path"].as_str());
    let home = crate::profile::context::home();
    path.and_then(|path| redact::kept_path(path, &home))
        .is_some_and(|file| matches!(file.try_exists(), Ok(false)))
}

/// What came of the last start of a session whose agent is gone.
#[derive(Debug, PartialEq)]
enum Start {
    Fine,
    /// It was started just now, and ended before it was sent anything.
    Short,
    /// What it was sent never reached its agent, so waking it again would do the same.
    Untaken,
}

fn last_start(r: &Value, logged: &[Map<String, Value>]) -> Start {
    let woke = r.as_object().and_then(woke_at);
    let since = woke.or(r["startedAt"].as_str()).unwrap_or_default();
    let after = |at: &Value| at.as_str().is_some_and(|at| at >= since);
    let mut events = r["events"].as_array().into_iter().flatten();
    if !events.any(|e| e["type"] == "send" && after(&e["at"])) {
        let short = now_ms() - iso_ms(since).unwrap_or_default() < STARTING_MS;
        return if short { Start::Short } else { Start::Fine };
    }
    // A Chat's host takes a prompt before its agent does, so the agent's own word counts, unless
    // its hooks say nothing at all (Codex with Mesa's untrusted).
    let took = |e: &Map<String, Value>| {
        (e["event"] == "UserPromptSubmit" || e["event"] == "Stop") && after(&e["at"])
    };
    if logged.is_empty() || logged.iter().any(took) {
        Start::Fine
    } else {
        Start::Untaken
    }
}

/// Whether the agent of `r` runs with apps that the bot may not use now, or without some it may. One that
/// starts again reads its record, which has them, and keeps its conversation.
fn runs_behind(bot: &Value, r: &Value, up: bool) -> bool {
    up && !workers::starts_later(r) && crate::bots::apps::behind(bot, r)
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
        || brief::workers_changed(bot, r["goal"].as_str().unwrap_or_default())
        || brief::purpose_changed(config, bot, r["goal"].as_str().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_agent_that_runs_is_behind_on_the_apps() {
        let bot = json!({"appsAt": "2026-01-02T00:00:00.000Z"});
        let mut r = json!({"startedAt": "2026-01-01T00:00:00.000Z"});
        assert!(runs_behind(&bot, &r, true) && !runs_behind(&bot, &r, false));
        r["sleeping"] = json!({"at": "2026-01-01T01:00:00.000Z"});
        assert!(!runs_behind(&bot, &r, true));
    }

    #[test]
    fn a_start_is_bad_only_when_the_agent_never_took_what_it_was_sent() {
        let start = |sent: &str, logged: &[(&str, &str)]| {
            let r = json!({"startedAt": "2026-01-01T10:00:00.000Z", "events": [
                {"type": "woke", "at": "2026-01-01T11:00:00.000Z"}, {"type": "send", "at": sent}]});
            let line = |(event, at): &(&str, &str)| json!({"event": event, "at": at});
            let logged = logged.iter().map(|e| line(e).as_object().unwrap().clone());
            last_start(&r, &logged.collect::<Vec<_>>())
        };
        let (before, after) = ("2026-01-01T10:30:00.000Z", "2026-01-01T11:00:01.000Z");
        let old = ("Stop", before);
        assert_eq!(start(before, &[old]), Start::Fine);
        assert_eq!(start(after, &[old]), Start::Untaken);
        assert_eq!(
            start(after, &[old, ("SessionStart", after)]),
            Start::Untaken
        );
        assert_eq!(
            start(after, &[old, ("UserPromptSubmit", after)]),
            Start::Fine
        );
        assert_eq!(start(after, &[]), Start::Fine);
    }
}
