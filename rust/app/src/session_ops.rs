//! The running-session operations past their refusals (lookups.rs): `mesa logs <session>`, and
//! `archive` / `unarchive` of a session that is over (sessions/service/inspect.ts). A live
//! session to stop first, a resume, or anything that does not read here is the original's.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs" => logs(call),
        "archive" => archive(call),
        "unarchive" => unarchive(call),
        "stop" if !call.values.given("descendants") => crate::stop::stop(call),
        "interrupt" => interrupt(call),
        "prompt" => crate::pending::answer(call),
        "panel" => crate::panel::answer(call),
        "awake" => awake(call),
        "sleep" => crate::stop::sleep(call),
        "goal" => goal(call),
        "diff" => crate::session_diff::answer(call),
        _ => None,
    }
}

/// labels.ts NO_OUTPUT_LOG.
const NO_OUTPUT_LOG: &str = "it has not started, or config sessions.log was off when it did, or it started before Mesa kept output logs";
/// output-log.ts: a tail reads TAIL_BYTES of its end first.
const TAIL_BYTES: u64 = 64 * 1024;

/// The session's record as store.get reads it; `None` when it does not read here.
fn record(call: &Call, id: &str) -> Option<(String, Map<String, Value>)> {
    let dir = crate::profile::path(call, "sessions")?;
    let found = crate::records::get(Path::new(&dir), id)?;
    Some((dir, found))
}

/// `mesa goal` (start/goal.ts `sessionGoal`): the goal it was started with, or not_found.
fn goal(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let (_, found) = record(call, id)?;
    let Some(goal) = found.get("goal") else {
        let message = format!("session {id} has no goal");
        return Some(crate::output::fail(call.json, "not_found", &message));
    };
    let goal = goal.as_str()?;
    Some(say_data(call.json, &json!({"id": id, "goal": goal}), goal))
}

/// `mesa logs <session>`: its journal for a Structured session, else its output log as plain text.
fn logs(call: &Call) -> Option<ExitCode> {
    let id = call.one("source")?;
    if id.contains(':') {
        return None;
    }
    let tail = match call.values.value("tail") {
        Some(v) => Some(usize::try_from(crate::lookups::whole(v)?).ok()?),
        None => None,
    };
    let (_, found) = record(call, id)?;
    let (path, lines) = if found.get("view").and_then(Value::as_str) == Some("structured") {
        let file = crate::host_session::journal_file(call, id)?;
        if file.exists() {
            let text = String::from_utf8_lossy(&fs::read(&file).ok()?).into_owned();
            let lines: Vec<String> = text
                .split('\n')
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect();
            (Some(file), Some(last(lines, tail)))
        } else {
            (None, None)
        }
    } else {
        let file = Path::new(&crate::profile::path(call, "logs")?).join(format!("{id}.log"));
        if file.exists() {
            let lines = output_tail(&file, tail)?;
            (Some(file), Some(lines))
        } else {
            (None, None)
        }
    };
    let lines = lines.unwrap_or_default();
    let text = match &path {
        Some(_) => lines.join("\n"),
        None => format!("session {id} has no output log: {NO_OUTPUT_LOG}"),
    };
    let path = path.map(|p| p.to_string_lossy().into_owned());
    Some(say_data(
        call.json,
        &json!({"session": id, "path": path, "lines": lines}),
        &text,
    ))
}

/// The last `tail` of `lines`, every one without it.
fn last(mut lines: Vec<String>, tail: Option<usize>) -> Vec<String> {
    if let Some(n) = tail {
        lines.drain(..lines.len().saturating_sub(n));
    }
    lines
}

/// output-log.ts `outputTail`: a log too big is cut first (run_result.rs `cut`).
fn output_tail(file: &Path, tail: Option<usize>) -> Option<Vec<String>> {
    crate::run_result::cut(file.to_str()?)?;
    let size = fs::metadata(file).ok()?.len();
    let Some(want) = tail else {
        return Some(plain_lines(&String::from_utf8_lossy(&fs::read(file).ok()?)));
    };
    let mut chunk = TAIL_BYTES;
    loop {
        let start = size.saturating_sub(chunk);
        let mut f = fs::File::open(file).ok()?;
        f.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = Vec::new();
        f.take(size - start).read_to_end(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let mut parts: Vec<&str> = text.split('\n').collect();
        if start > 0 {
            parts.remove(0);
        }
        let lines = plain_lines(&parts.join("\n"));
        if start == 0 || lines.len() >= want {
            return Some(last(lines, Some(want)));
        }
        chunk *= 2;
    }
}

/// `plainLines`: plainText, then each line's trailing spaces and the blank lines dropped.
fn plain_lines(raw: &str) -> Vec<String> {
    crate::terminal_text::plain_text(raw)
        .split('\n')
        .map(|l| l.trim_end_matches(crate::schema::is_js_space))
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `archive` of a session that is over: `archivedAt` set once, and no receipt (its spec has no
/// kind). A live one is stopped first, which is the original's.
fn archive(call: &Call) -> Option<ExitCode> {
    if !call.rest("more").is_empty() {
        return None;
    }
    let id = call.one("session")?;
    let (dir, found) = record(call, id)?;
    if found.get("archivedAt").is_none() && found.get("endedAt").is_none() {
        let live = Value::Object(found);
        if let Err(code) = crate::stop::stop_first(call, Path::new(&dir), &live)? {
            return Some(code);
        }
    }
    let now = crate::state::now_iso();
    let written = crate::records::update(Path::new(&dir), id, |current| {
        let at = current
            .get("archivedAt")
            .cloned()
            .unwrap_or_else(|| json!(now));
        vec![("archivedAt", Some(at))]
    })?
    .ok()?;
    recorded(call, written, &format!("archived {id}"))
}

/// `unarchive`: `archivedAt` cleared, the session left as it is; with --resume its conversation
/// reopened as a new session too (resume.rs), or a warning saying why not.
fn unarchive(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let (dir, found) = record(call, id)?;
    // --resume: what decides the original's settled before archivedAt is cleared.
    let resuming = if call.values.given("resume") {
        let ctx = crate::launch::Ctx::new(call, crate::config::open(call)?.ok()?)?;
        crate::resume::ours(&found)?;
        Some(ctx)
    } else {
        None
    };
    let written =
        crate::records::update(Path::new(&dir), id, |_| vec![("archivedAt", None)])?.ok()?;
    let Some(ctx) = resuming else {
        return recorded(call, written, &format!("unarchived {id}"));
    };
    let mut data = written;
    let (said, warning) = match crate::resume::resume(call, &ctx, &found)? {
        Ok((resumed, _, warning)) => {
            let said = format!(
                "unarchived {id}, resumed as {}",
                resumed.get("id")?.as_str()?
            );
            data.insert("resumed".into(), Value::Object(resumed));
            (said, warning)
        }
        Err((_, message)) => (
            format!("unarchived {id}"),
            Some(format!("unarchived, not resumed: {message}")),
        ),
    };
    data.insert("receipt".into(), Value::Null);
    let text = match warning {
        Some(w) => {
            let text = format!("{said}\nwarning: {w}");
            data.insert("warning".into(), json!(w));
            text
        }
        None => said,
    };
    Some(say_data(call.json, &Value::Object(data), &text))
}

/// `mesa rename <session> <name>` (inspect.ts `rename`, edits.ts `renameSession`): the name
/// trimmed onto the record; its spec has no kind, so no receipt. --auto names it with Claude Haiku,
/// which is the original's.
pub fn rename(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let name = call.one("name");
    if call.values.given("auto") == name.is_some() {
        return Some(crate::output::usage_error(
            call.json,
            "pass either a name or --auto",
        ));
    }
    let Some(name) = name else {
        // shortcut: autoName asks Claude Haiku, which this port does not; an unknown id still answers.
        return crate::lookups::session(call, id);
    };
    // sessionName runs before the record is read.
    let name = crate::schema::js_trim(name);
    if name.is_empty() {
        return Some(crate::output::usage_error(call.json, "the name is empty"));
    }
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::path(call, "sessions")?;
    let written =
        match crate::records::update(Path::new(&dir), id, |_| vec![("name", Some(json!(name)))])? {
            Ok(written) => written,
            Err(message) => return Some(crate::output::fail(call.json, "not_found", &message)),
        };
    let text = format!("renamed {id} to {name}");
    recorded(call, written, &text)
}

/// recordedOutput of an action with no receipt: its record, `receipt: null`.
fn recorded(call: &Call, mut written: Map<String, Value>, text: &str) -> Option<ExitCode> {
    written.insert("receipt".into(), Value::Null);
    Some(say_data(call.json, &Value::Object(written), text))
}

/// sessions/host/interrupt.ts `interruptSession`: a Structured session's agent stopped mid-turn
/// through its host's socket, `{"type":"interrupt"}` and one reply line back (socket.ts askHost).
fn interrupt(call: &Call) -> Option<ExitCode> {
    use crate::output::{fail, usage_error};
    let id = call.one("session")?;
    let (_, found) = record(call, id)?;
    if found.get("view").and_then(Value::as_str) != Some("structured") {
        let message = format!(
            "session {id} is not in Structured view; in its terminal, Esc interrupts the agent"
        );
        return Some(usage_error(call.json, &message));
    }
    let socket = Path::new(&crate::profile::path(call, "hosts")?).join(format!("{id}.sock"));
    let unavailable = |why: &str| {
        Some(fail(
            call.json,
            "agent_unavailable",
            &format!("session {id}: {why}"),
        ))
    };
    let reply = match crate::host::ask(&socket, "{\"type\":\"interrupt\"}") {
        None | Some(Value::Null) => return unavailable("its host does not answer"),
        Some(reply) => reply,
    };
    if !crate::js_json::truthy(&reply["ok"]) {
        return unavailable(&crate::host::js_string(&reply["error"]));
    }
    let data = json!({"session": id, "interrupted": true, "receipt": null});
    Some(say_data(
        call.json,
        &data,
        &format!("Interrupted {id}'s agent"),
    ))
}

/// `mesa awake` with no mode: sessions.keepAwake, whether it wants the Mac awake, and how many of
/// the board's Mesa sessions work now. A mode to set is config's write, the original's.
fn awake(call: &Call) -> Option<ExitCode> {
    const MODES: [&str; 3] = ["off", "on", "working"];
    if let Some(mode) = call.one("mode")
        && !MODES.contains(&mode)
    {
        let message = format!("mode must be {}", MODES.join(", "));
        return Some(crate::output::usage_error(call.json, &message));
    }
    // config.set, config.get, then the board, as core runs them. A board look that is the
    // original's after the set runs it again, which writes the same file: the set is idempotent.
    if let Some(mode) = call.one("mode")
        && let Err(code) = crate::config_set::set(call, "sessions.keepAwake", json!(mode))?
    {
        return Some(code);
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let mode = config["sessions"]["keepAwake"].as_str()?.to_owned();
    let rows = match crate::board::empty(call) {
        Some(()) => Vec::new(),
        None => match crate::board_look::rows(call, "board")? {
            Ok(rows) => rows,
            Err(failed) => return Some(failed.print(call.json)),
        },
    };
    let working = rows
        .iter()
        .filter(|r| r["managed"] == true && r["lastState"]["state"] == "working")
        .count();
    let wanted = mode == "on" || (mode == "working" && working > 0);
    let keeping = if wanted {
        "keeping the Mac awake"
    } else {
        "not keeping the Mac awake"
    };
    let text = format!("keep awake: {mode}; {keeping} ({working} working)");
    let data = json!({"mode": mode, "wanted": wanted, "working": working});
    Some(say_data(call.json, &data, &text))
}
