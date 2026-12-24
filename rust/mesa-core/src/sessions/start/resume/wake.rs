//! `mesa wake` (sessions/start/wake.ts `wakeSession`, the service's `wake`, the CLI's
//! commands/wake.ts): a sleeping session's conversation reopened in its own window, folder and
//! worktree, claimed under the record's lock and put back to sleep when its start fails: a
//! background job's window attached to it again, a review with its deny rules, and its additional
//! projects' worktrees as extra folders.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::command as agents;
use crate::cli::dispatch::Call;
use crate::cli::output::fail;
use crate::sessions::start::launch::{Ctx, Refusal};

pub fn answer(call: &Call, config: Value) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let Some(ctx) = Ctx::new(call, config) else {
        return Some(fail(
            json,
            "internal",
            "cannot find mesa's own path or HOME",
        ));
    };
    // store.get: a record that does not read, or none, is core's error.
    let found = match crate::sessions::start::open::find(&ctx, id) {
        Some(Some(found)) => found,
        Some(None) => return Some(fail(json, "not_found", &format!("no session {id}"))),
        None => {
            let message = format!("session {id}'s record does not read");
            return Some(fail(json, "invalid_config", &message));
        }
    };
    let (record, warning) = match wake(call, &ctx, found) {
        Some(Ok(done)) => done,
        Some(Err((code, message))) => return Some(fail(json, code, &message)),
        None => {
            return Some(fail(
                json,
                "internal",
                &format!("could not wake session {id}"),
            ));
        }
    };
    let mut data = record;
    data.insert("receipt".into(), Value::Null);
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("woke {id}\nwarning: {w}")
        }
        None => format!("woke {id}"),
    };
    Some(crate::cli::output::say_data(
        json,
        &Value::Object(data),
        &text,
    ))
}

/// `wakeSession` of record `found`: its record started and the start's warning, or core's
/// refusal (a start that fails puts it back to sleep); `None` for a step that could not be taken.
pub fn wake(call: &Call, ctx: &Ctx, found: Map<String, Value>) -> Option<Result<Woke, Refusal>> {
    let id = found.get("id")?.as_str()?.to_owned();
    let text = |k: &str| found.get(k).and_then(Value::as_str);
    let not_asleep = || {
        let message = format!("session {id} is not asleep; mesa attach {id}");
        Some(Err(("usage", message)))
    };
    let ended = text("endedAt").is_some_and(|e| !e.is_empty());
    let Some(slept) = found.get("sleeping").cloned() else {
        return not_asleep();
    };
    let agent = text("agent")?.to_owned();
    if ended || agent == "terminal" {
        return not_asleep();
    }
    // A bot's own Home has no limit to keep to.
    if found.get("bot").is_none()
        && let Err(failure) = crate::bots::crew::workers::place(call, &found)
    {
        return Some(Err((failure.code, failure.message)));
    }
    let project = text("project")?.to_owned();
    let dir = match crate::sessions::start::launch::project_dir(call, &project)? {
        Ok(dir) => dir,
        Err(refusal) => return Some(Err(refusal)),
    };
    let folder = match crate::sessions::start::launch::folder_of(&found, dir.as_deref()) {
        Ok(folder) => folder,
        Err(refusal) => return Some(Err(refusal)),
    };
    if !Path::new(&folder).exists() {
        let message = format!("session {id}'s folder {folder} is gone");
        return Some(Err(("not_found", message)));
    }
    if let Some(why) = crate::sessions::start::open::probe(&agent) {
        return Some(Err((why.code, why.message)));
    }
    // resumeCommand: a background job's id, else the conversation's; its window attaches to a job.
    let Some(conversation) = text("backgroundId")
        .or(text("agentSessionId"))
        .map(str::to_owned)
    else {
        let message = format!("session {id} has no conversation to reopen");
        return Some(Err(("usage", message)));
    };
    let dirs = crate::sessions::start::additional::dirs(&found);
    let deny = agents::review_deny(&agent, found.get("review"));
    let carried = crate::sessions::start::additional::carried(call, &found)?;
    // Settled before the claim: tmux to list on, skills to link, Codex's hooks.
    let skills = match &dir {
        Some(_) => Some(crate::skills::service::linker(call, &project)?),
        None => None,
    };
    let codex_untrusted = crate::sessions::start::open::codex_untrusted(ctx, &agent)?;
    let session = found["tmux"]["session"].as_str()?.to_owned();
    let window = found["tmux"]["window"].as_str()?.to_owned();
    crate::sessions::window::tmux::windows(&ctx.socket, Some(&session)).ok()?;
    let sessions = Path::new(&ctx.sessions);
    let mut claimed = false;
    // A bot's mode may have changed while it slept, so its record alone says.
    let kept = crate::sessions::host::mode_kept::mode_kept(call, &found)
        .filter(|_| text("permissionMode").is_none());
    let at = crate::shared::state::now_iso();
    let claim = crate::sessions::record::store::edit(sessions, &id, |current| {
        let ended = current
            .get("endedAt")
            .and_then(Value::as_str)
            .is_some_and(|e| !e.is_empty());
        if current.get("sleeping").map(|s| &s["at"]) != Some(&slept["at"]) || ended {
            return true;
        }
        claimed = true;
        current.shift_remove("sleeping");
        // What the old agent says as it goes is not the woken one's, as in a switch.
        current.insert("switching".into(), json!({"at": at}));
        true
    });
    claim?;
    if !claimed {
        return not_asleep();
    }
    // Claimed, so no other wake is opening it: what the sleep left, or is still ending, gives way.
    if clear(call, ctx, &id, (&session, &window), text("view")) && agent == "claude" {
        crate::sessions::native::discover::claude_gone(&conversation);
    }
    let at = crate::shared::state::now_iso();
    let record = crate::sessions::record::store::edit(sessions, &id, |current| {
        current.shift_remove("switching");
        let mut state = current["lastState"].clone();
        state["state"] = json!("idle");
        state["at"] = json!(at);
        state["source"] = json!("tmux");
        current.insert("lastState".into(), state);
        if let Some(mode) = &kept {
            current.insert("agentMode".into(), json!(mode));
        }
        if let Some(Value::Array(events)) = current.get_mut("events") {
            events.push(json!({"type": "woke", "at": at}));
        }
        true
    });
    let record = record?;
    let reads = crate::bots::home::reads::of(&found);
    let launch = agents::Launch {
        defaults: &crate::agents::permission_modes::record_defaults(&ctx.config["agents"], &record),
        model: text("model"),
        effort: text("effort"),
        reads: reads.as_deref(),
    };
    let mode = text("mode");
    let command = |r: &serde_json::Map<String, Value>| {
        let resume = agents::Resume {
            id: r.get("id")?.as_str()?,
            logs: &ctx.logs,
            conversation: &conversation,
            folder: &folder,
            mode,
            dirs: &dirs,
            disallowed: &deny,
        };
        agents::resume_command(&agent, &launch, &resume)
    };
    let start = crate::sessions::start::launch::Start {
        carried,
        additional: Vec::new(),
        worktree: None,
        project: dir.as_deref(),
        skills,
        codex_untrusted,
        command: &command,
        in_place: false,
    };
    let started = crate::sessions::start::launch::start(ctx, record, &start);
    Some(match started {
        Ok(done) => Ok(done),
        Err(refusal) => {
            crate::sessions::record::store::edit(sessions, &id, |current| {
                let ended = current
                    .get("endedAt")
                    .and_then(Value::as_str)
                    .is_some_and(|e| !e.is_empty());
                if current.get("sleeping").is_none() && !ended {
                    current.insert("sleeping".into(), slept.clone());
                }
                true
            });
            Err(refusal)
        }
    })
}

/// Closes every window of the sleeping session `id`, by index as they may share the name: whether
/// an agent still ran in one. A Chat's host is first asked to stop, as a new one is refused while
/// it runs.
fn clear(
    call: &Call,
    ctx: &Ctx,
    id: &str,
    (session, window): (&str, &str),
    view: Option<&str>,
) -> bool {
    use crate::sessions::window::tmux;
    if view == Some("structured") {
        let hosts = crate::profile::context::path_of(call, "hosts");
        let socket = Path::new(&hosts).join(format!("{id}.sock"));
        let mut waited = 0;
        if crate::sessions::host::client::ask(&socket, r#"{"type":"stop"}"#).is_some() {
            while waited < HOST_WAIT_MS && std::os::unix::net::UnixStream::connect(&socket).is_ok()
            {
                std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
                waited += POLL_MS;
            }
        }
    }
    let rows = tmux::windows(&ctx.socket, Some(session)).unwrap_or_default();
    let mut ran = false;
    // From the last, as a server that renumbers moves only those after the one closed.
    for row in rows.iter().rev().filter(|w| w["window"] == window) {
        ran |= row["dead"] != true;
        let target = format!("={session}:{}", row["index"]);
        let _ = tmux::call(&ctx.socket, &["kill-window", "-t", &target]);
    }
    ran
}

/// How long a sleeping Chat's host has to stop before the wake goes on.
const HOST_WAIT_MS: u64 = 5000;

/// A woken record and its start's warning.
pub type Woke = (Map<String, Value>, Option<String>);

/// How long a woken agent has to take input before a send types anyway (WAKE_WAIT_MS, #898).
const WAKE_WAIT_MS: u64 = 30_000;
const POLL_MS: u64 = 250;

/// wake.ts `agentStarted`: whether session `id`'s agent logged a SessionStart at or after
/// `since` (it takes input) within WAKE_WAIT_MS, reading only the lines appended since each look.
pub fn agent_started(events: &Path, id: &str, since: &str) -> bool {
    let mut offset = 0;
    let mut waited = 0;
    loop {
        if let Some((read, next)) = crate::hooks::events::scan(events, id, offset) {
            offset = next;
            if read.iter().any(|e| {
                e.get("event").and_then(Value::as_str) == Some("SessionStart")
                    && e.get("at")
                        .and_then(Value::as_str)
                        .is_some_and(|at| at >= since)
            }) {
                return true;
            }
        }
        if waited >= WAKE_WAIT_MS {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
        waited += POLL_MS;
    }
}
