//! `mesa sessions view <session> <view> [--interrupt]` (sessions/start/switch-view.ts `switchView`,
//! recorded as sessions/service/continue.ts `switchView` records it: no receipt, its warning;
//! ADR-0029): an agent's session switched between Structured and Terminal view, its
//! agent stopped (a Structured one through its host's socket, a Terminal one as `mesa stop` asks
//! it) and the same conversation resumed in the window it has, never two processes at once.

use std::cell::Cell;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::command as agents;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::host::controls::in_turn;
use crate::sessions::start::launch::Ctx;
use crate::shared::formats::js_json::truthy;

/// A switch marker older than this is a crashed switch's, and a new switch takes it over.
const STALE_SWITCH_MS: i64 = 2 * 60_000;
/// signals/state.ts PROCESS.
const PROCESS: f64 = 0.85;

pub fn answer(call: &Call, config: Value) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let to = call.arg("view");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let switched = match Ctx::new(call, config) {
        None => Err(Failure::internal("cannot find mesa's own path or HOME")),
        Some(ctx) => crate::sessions::record::store::record(Path::new(&ctx.sessions), id)
            .and_then(|found| switch(call, &ctx, found, to, call.values.given("interrupt"), None)),
    };
    let (record, switched, warning) = match switched {
        Ok(done) => done,
        Err(failure) => return Some(failure.answer(json)),
    };
    let mut data = Value::Object(record);
    data["switched"] = json!(switched);
    let text = if switched {
        format!("switched {id} to {to} view")
    } else {
        format!("{id} is in {to} view")
    };
    Some(crate::receipts::write::recorded(
        json,
        data,
        &text,
        (Value::Null, warning),
    ))
}

/// The switched record, whether it switched, and its start's warning.
type Switched = (Map<String, Value>, bool, Option<String>);

/// Non-empty `agentSessionId` on `record`, when it has one.
fn session_id(record: &Map<String, Value>) -> Option<&str> {
    record
        .get("agentSessionId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// Resume only the same idle Terminal conversation the phone asked about.
pub(crate) fn restart_model(call: &Call, row: &Value, model: &str) -> Result<(), Failure> {
    let ctx = Ctx::new(call, crate::profile::config::opened(call)?)
        .ok_or_else(|| Failure::internal("cannot find mesa's own path or HOME"))?;
    let id = row["id"].as_str().unwrap_or_default();
    let found = crate::sessions::record::store::record(Path::new(&ctx.sessions), id)?;
    if found.get("agent") != row.get("agent")
        || session_id(&found).is_none()
        || found.get("agentSessionId") != row.get("agentSessionId")
        || found.get("view").is_some_and(|v| v != "terminal")
        || found.contains_key("archivedAt")
        || found.contains_key("backgroundId")
        || row["lastState"]["state"] != "idle"
        || found
            .get("lastState")
            .is_none_or(|state| state["state"] != "idle" || state["at"] != row["lastState"]["at"])
    {
        return Err(Failure::usage(
            "Wait for the Terminal session to be idle and refresh its controls.",
        ));
    }
    if let Some(why) =
        agents::session_model_refusal(row["agent"].as_str().unwrap_or_default(), Some(model), None)
    {
        return Err(Failure::usage(why));
    }
    switch(call, &ctx, found, "terminal", false, Some(model)).map(|_| ())
}

/// `switchView` of record `found` to view `to`.
fn switch(
    call: &Call,
    ctx: &Ctx,
    found: Map<String, Value>,
    to: &str,
    interrupt: bool,
    model: Option<&str>,
) -> Result<Switched, Failure> {
    let id = found["id"].as_str().unwrap_or_default().to_owned();
    let refuse = |why: &str| Failure::new("usage", format!("session {id} {why}"));
    let lost = |what: &str| Failure::internal(format!("could not switch session {id}: {what}"));
    let text = |k: &str| found.get(k).and_then(Value::as_str);
    let agent = text("agent").unwrap_or_default().to_owned();
    if text("kind") != Some("interactive") || agents::binary(&agent).is_none() {
        return Err(refuse("runs no agent, so it has no Structured view"));
    }
    let view = text("view").unwrap_or("terminal").to_owned();
    if view == to && model.is_none() {
        return Ok((found, false, None));
    }
    // Before the agent is stopped: its start again would be refused.
    crate::profile::managed::agents::starts(&agent)?;
    let r = Value::Object(found.clone());
    if truthy(&r["endedAt"]) || truthy(&r["sleeping"]) || r["lastState"]["state"] == "queued" {
        return Err(refuse(&format!(
            "is not running; mesa resume or mesa wake {id} first"
        )));
    }
    if truthy(&r["background"]) {
        return Err(refuse(
            "runs in Claude's background mode, which has no views",
        ));
    }
    let conversation = session_id(&found);
    if agent == "claude" && conversation.is_none() {
        return Err(refuse("has no Claude session id to resume"));
    }
    let transcript = match (agent.as_str(), conversation) {
        ("claude", Some(id)) => crate::usage::readers::transcript("claude", id).flatten(),
        _ => None,
    };
    // Refused before the TUI stops: the host's `claude -p` would fail on it and end the session.
    if to == "structured"
        && transcript.is_some_and(|t| {
            crate::agents::claude::code_mode::terminal_only(
                &t,
                &crate::agents::claude::code_mode::installed(),
            )
        })
    {
        return Err(refuse(&format!(
            "runs in Claude's Code Mode, which this Claude Code resumes only in Terminal view; the app's Chat shows it without a restart, and Claude Code {} resumes it",
            crate::agents::claude::code_mode::RESUMES
        )));
    }
    let tmux = |f: crate::sessions::window::tmux::Failed| Failure::new(f.code, f.message);
    let pane = crate::sessions::window::tmux::found_window(call, &r).map_err(tmux)?;
    let pane = pane
        .filter(|p| p["dead"] != true)
        .ok_or_else(|| refuse(&format!("is not running; mesa resume {id} first")))?;
    let refusal =
        |(code, message): crate::sessions::start::launch::Refusal| Failure::new(code, message);
    let project = text("project").unwrap_or_default().to_owned();
    let dir = crate::sessions::start::launch::project_dir(call, &project)
        .ok_or_else(|| lost("its project does not read"))?
        .map_err(refusal)?;
    let folder =
        crate::sessions::start::launch::folder_of(&found, dir.as_deref()).map_err(refusal)?;
    if !Path::new(&folder).exists() {
        let message = format!("session {id}'s folder {folder} is gone");
        return Err(Failure::new("not_found", message));
    }
    let mid_turn = "is mid-turn: wait for it to finish, or interrupt and switch (--interrupt)";
    if in_turn(&found) && !interrupt {
        return Err(refuse(mid_turn));
    }
    let sessions = Path::new(&ctx.sessions);
    let at = crate::shared::state::now_iso();
    let at_ms = crate::shared::state::now_ms();
    let mut refused = None;
    crate::sessions::record::store::edit(sessions, &id, |current| {
        let since = current
            .get("switching")
            .and_then(|s| s["at"].as_str())
            .and_then(crate::shared::formats::schema::iso_ms)
            .map_or(i64::MAX, |then| at_ms - then);
        // Decided on `found`: what changed since, another switch or a new turn, is checked again.
        refused = if since < STALE_SWITCH_MS {
            Some("is switching already")
        } else if current.get("view") != found.get("view") {
            Some("changed view while the switch began; try again")
        } else if model.is_some() && *current != found {
            Some("changed before the restart. Refresh its controls.")
        } else if in_turn(current) && !interrupt {
            Some(mid_turn)
        } else {
            current.insert("switching".into(), json!({"at": at}));
            None
        };
        true
    })
    .ok_or_else(|| lost("its record was not written"))?;
    if let Some(why) = refused {
        return Err(refuse(why));
    }
    let release = || {
        crate::sessions::record::store::edit(sessions, &id, |current| {
            if current
                .get("switching")
                .is_some_and(|s| s["at"] == at.as_str())
            {
                current.shift_remove("switching");
            }
            true
        })
    };
    let mode = crate::sessions::host::mode_kept::mode_kept(call, &found);
    // Set once the old process is gone: a failure after it leaves the session exited, not idle.
    let gone = Cell::new(false);
    let started = (|| -> Result<Option<String>, Failure> {
        if view == "structured" {
            let socket = Path::new(&crate::profile::context::path_of(call, "hosts"))
                .join(format!("{id}.sock"));
            if interrupt {
                crate::sessions::host::client::ask(&socket, r#"{"type":"interrupt"}"#);
            }
            crate::sessions::host::client::ask(&socket, r#"{"type":"stop"}"#);
        }
        // Keep the window so an attached view cannot fall to a sibling.
        if model.is_some() {
            let live = crate::sessions::window::tmux::found_window(call, &r).map_err(tmux)?;
            if live.as_ref().is_none_or(|p| {
                p["dead"] == true
                    || p["panePid"].is_null()
                    || p["panePid"] != pane["panePid"]
                    || p["command"] != pane["command"]
                    || p["command"]
                        .as_str()
                        .is_none_or(crate::sessions::window::tmux::is_shell)
            }) {
                return Err(refuse("no longer has the same agent running"));
            }
            let mut current = crate::sessions::record::store::record(sessions, &id)?;
            let marker = current.shift_remove("switching");
            if marker.is_none_or(|m| m["at"] != at) || current != found {
                return Err(refuse("changed during the restart. Refresh its controls."));
            }
            // Never type /exit into a remote composer that may contain an unsent draft.
            let target = (
                r["tmux"]["session"].as_str().unwrap_or_default(),
                r["tmux"]["window"].as_str().unwrap_or_default(),
            );
            crate::sessions::window::tmux::end_pane(&ctx.socket, target).map_err(tmux)?;
            gone.set(true);
        } else {
            crate::sessions::end::stop::quit_agent(call, &r, view == "structured", true)
                .map_err(tmux)?;
        }
        // shortcut: Codex and Antigravity list no processes, so their stop is the pane's.
        if agent == "claude"
            && let Some(conversation) = conversation
            && let Some(pid) = crate::sessions::native::discover::claude_gone(conversation)
                .ok_or_else(|| lost("claude's listing does not read"))?
        {
            let pid = crate::shared::formats::js_json::number_text(pid);
            return Err(refuse(&format!(
                "still has claude running its conversation (pid {pid}); stop it first"
            )));
        }
        gone.set(true);
        // Stamped once the old process is gone, so its SessionEnd falls before it.
        let stopped = crate::shared::state::now_iso();
        let record = crate::sessions::record::store::edit(sessions, &id, |current| {
            current.insert("view".into(), json!(to));
            if let Some(mode) = &mode {
                current.insert("agentMode".into(), json!(mode));
            }
            super::restart::prepare(ctx, &found, current, &folder);
            if let Some(model) = model {
                current.insert("model".into(), json!(model));
            }
            // Idle from now, as after a wake: the new process's hooks speak next.
            let mut state = current["lastState"].clone();
            state["state"] = json!("idle");
            state["at"] = json!(stopped);
            state["source"] = json!("tmux");
            current.insert("lastState".into(), state);
            if let Some(Value::Array(events)) = current.get_mut("events") {
                events.push(json!({"type": "switched", "at": stopped, "to": to}));
            }
            true
        })
        .ok_or_else(|| lost("its record was not written"))?;
        start_in_place(call, ctx, &found, record, dir.as_deref(), &folder)
            .ok_or_else(|| lost("its agent's start could not be prepared"))?
            .map_err(refusal)
    })();
    match started {
        Ok(warning) => {
            let record = release().ok_or_else(|| lost("its record was not written"))?;
            Ok((record, true, warning))
        }
        Err(failure) => {
            release();
            // Its pane-died and SessionEnd were the switch's, so the exit is recorded here.
            if gone.get() {
                let now = crate::shared::state::now_iso();
                crate::sessions::record::store::edit(sessions, &id, |current| {
                    current.insert(
                        "lastState".into(),
                        json!({"state": "failed", "confidence": PROCESS, "at": now, "source": "tmux"}),
                    );
                    if let Some(Value::Array(events)) = current.get_mut("events") {
                        events.push(json!({"type": "exited", "at": now}));
                    }
                    true
                });
            }
            Err(failure)
        }
    }
}

/// `startSession` in place with `resumeCommand` when a conversation exists, else a fresh
/// `startCommand` (with no goal): its start's warning, or core's refusal; `None` for a step that
/// could not be taken.
fn start_in_place(
    call: &Call,
    ctx: &Ctx,
    found: &Map<String, Value>,
    record: Map<String, Value>,
    dir: Option<&str>,
    folder: &str,
) -> Option<Result<Option<String>, crate::sessions::start::launch::Refusal>> {
    let text = |k: &str| found.get(k).and_then(Value::as_str);
    let agent = text("agent")?;
    let project = text("project")?;
    let deny = crate::bots::advisor::link::deny_again(call, agent, found);
    let carried = crate::sessions::start::additional::carried(call, found)?;
    let skills = match dir {
        Some(_) => Some(crate::skills::service::linker(call, project)?),
        None => None,
    };
    let codex_untrusted = crate::sessions::start::open::codex_untrusted(ctx, agent)?;
    let command = |r: &Map<String, Value>| super::restart::command(ctx, r, folder, &deny);
    let start = crate::sessions::start::launch::Start {
        carried,
        additional: Vec::new(),
        worktree: None,
        project: dir,
        skills,
        codex_untrusted,
        command: &command,
        in_place: true,
    };
    Some(crate::sessions::start::launch::start(ctx, record, &start).map(|(_, warning)| warning))
}
