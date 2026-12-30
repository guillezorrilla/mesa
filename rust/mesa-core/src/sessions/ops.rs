//! The running-session operations past their refusals (sessions/record/lookups.rs): `mesa logs <session>`, and
//! `archive` / `unarchive` of a session that is over (sessions/service/inspect.ts). A live
//! session to stop first, a resume, or anything that does not read here is the original's.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs" => logs(call),
        "archive" => archive(call),
        "unarchive" => unarchive(call),
        "stop" if !call.values.given("descendants") => crate::sessions::end::stop::stop(call),
        "interrupt" => interrupt(call),
        "prompt" => crate::sessions::answer::pending::answer(call),
        "panel" => Some(crate::sessions::window::panel::answer(call)),
        "scrollback" => Some(crate::sessions::window::scrollback::answer(call)),
        "awake" => awake(call),
        "sleep" => crate::sessions::end::stop::sleep(call),
        "goal" => goal(call),
        "diff" => crate::sessions::diff::answer(call),
        "resize" => resize(call),
        _ => None,
    }
}

/// labels.ts NO_OUTPUT_LOG.
const NO_OUTPUT_LOG: &str = "it has not started, or config sessions.log was off when it did, or it started before Mesa kept output logs";
/// output-log.ts: a tail reads TAIL_BYTES of its end first.
const TAIL_BYTES: u64 = 64 * 1024;

/// The session's record as store.get reads it, past lookups::session's refusal of one that is
/// not there: else what core's get throws for one that does not read.
fn record(call: &Call, id: &str) -> Result<(String, Map<String, Value>), ExitCode> {
    let dir = crate::profile::context::path_of(call, "sessions");
    match crate::sessions::record::store::get(Path::new(&dir), id) {
        Some(found) => Ok((dir, found)),
        None => Err(unread(call, &dir, id)),
    }
}

fn unread(call: &Call, dir: &str, id: &str) -> ExitCode {
    crate::profile::fresh::unread(&Path::new(dir).join(format!("{id}.json"))).answer(call.json)
}

/// store.update's errors: a record gone (`not_found`), else one locked or not read.
fn updated(
    call: &Call,
    dir: &str,
    id: &str,
    written: Option<Result<Map<String, Value>, String>>,
) -> Result<Map<String, Value>, ExitCode> {
    match written {
        Some(Ok(written)) => Ok(written),
        Some(Err(message)) => Err(crate::cli::output::fail(call.json, "not_found", &message)),
        None => {
            let file = Path::new(dir).join(format!("{id}.json"));
            Err(crate::profile::fresh::unchanged(&file).answer(call.json))
        }
    }
}

/// `mesa goal` (start/goal.ts `sessionGoal`): the goal it was started with, or not_found.
fn goal(call: &Call) -> Option<ExitCode> {
    let id = call.arg("session");
    let found = match record(call, id) {
        Ok((_, found)) => found,
        Err(code) => return Some(code),
    };
    let Some(goal) = found.get("goal") else {
        let message = format!("session {id} has no goal");
        return Some(crate::cli::output::fail(call.json, "not_found", &message));
    };
    let goal = goal.as_str().unwrap_or_default();
    Some(say_data(call.json, &json!({"id": id, "goal": goal}), goal))
}

/// `mesa logs <session>`: its journal for a Structured session, else its output log as plain text.
fn logs(call: &Call) -> Option<ExitCode> {
    let id = call.arg("source");
    if id.contains(':') {
        return crate::logs::local::read::answer(call);
    }
    // lookups::answer refused a --tail that is no whole number.
    let tail = call
        .values
        .value("tail")
        .and_then(crate::sessions::record::lookups::whole)
        .map(|n| usize::try_from(n).unwrap_or(usize::MAX));
    let found = match record(call, id) {
        Ok((_, found)) => found,
        Err(code) => return Some(code),
    };
    let refused = |e: &std::io::Error, syscall: &str, file: &Path| {
        let message = crate::shared::state::node_error(e, syscall, &file.display().to_string());
        Some(crate::cli::output::Failure::internal(message).answer(call.json))
    };
    let (path, lines) = if found.get("view").and_then(Value::as_str) == Some("structured") {
        // INFALLIBLE: journal_file always names the file.
        let file = crate::sessions::host::session::journal_file(call, id);
        if file.exists() {
            let bytes = match fs::read(&file) {
                Ok(bytes) => bytes,
                Err(e) => return refused(&e, "open", &file),
            };
            let text = String::from_utf8_lossy(&bytes).into_owned();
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
        let file =
            Path::new(&crate::profile::context::path_of(call, "logs")).join(format!("{id}.log"));
        if file.exists() {
            let lines = match output_tail(&file, tail) {
                Ok(lines) => lines,
                Err(e) => return refused(&e, "open", &file),
            };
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

/// output-log.ts `outputTail`: a log too big is cut first (agents/reading/run_result.rs `cut`); a cut that
/// fails (its lock held) reads the log as it is.
fn output_tail(file: &Path, tail: Option<usize>) -> std::io::Result<Vec<String>> {
    let _ = crate::agents::reading::run_result::cut(&file.to_string_lossy());
    let size = fs::metadata(file)?.len();
    let Some(want) = tail else {
        return Ok(plain_lines(&String::from_utf8_lossy(&fs::read(file)?)));
    };
    let mut chunk = TAIL_BYTES;
    loop {
        let start = size.saturating_sub(chunk);
        let mut f = fs::File::open(file)?;
        f.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        f.take(size - start).read_to_end(&mut bytes)?;
        let text = String::from_utf8_lossy(&bytes);
        let mut parts: Vec<&str> = text.split('\n').collect();
        if start > 0 {
            parts.remove(0);
        }
        let lines = plain_lines(&parts.join("\n"));
        if start == 0 || lines.len() >= want {
            return Ok(last(lines, Some(want)));
        }
        chunk *= 2;
    }
}

/// `plainLines`: plainText, then each line's trailing spaces and the blank lines dropped.
fn plain_lines(raw: &str) -> Vec<String> {
    crate::sessions::window::terminal_text::plain_text(raw)
        .split('\n')
        .map(|l| l.trim_end_matches(crate::shared::formats::schema::is_js_space))
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `archive` of a session that is over: `archivedAt` set once, and no receipt (its spec has no
/// kind). A live one is stopped first, which is the original's.
fn archive(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let first = call.arg("session");
    if call.rest("more").is_empty() {
        return Some(match archived(call, first) {
            Ok(written) => return recorded(call, written, &format!("archived {first}")),
            Err(failure) => failure.answer(json),
        });
    }
    // inspect.ts `archiveEach` through each.ts `applyEach`: every id known first, then one at a
    // time in first-seen order, a failure kept as its item.
    let mut ids: Vec<&str> = Vec::new();
    for id in std::iter::once(first).chain(call.rest("more").iter().map(String::as_str)) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let unknown: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| {
            !matches!(
                crate::sessions::record::store::find(Path::new(&dir), id),
                Some(Ok(Some(_)))
            )
        })
        .collect();
    if !unknown.is_empty() {
        let message = format!("no session {}", unknown.join(", "));
        return Some(crate::cli::output::fail(json, "not_found", &message));
    }
    let mut items = Vec::new();
    let mut lines = Vec::new();
    for id in ids {
        match archived(call, id) {
            Ok(mut written) => {
                written.insert("receipt".into(), Value::Null);
                lines.push(format!("{id}: archived"));
                items.push(json!({"id": id, "ok": true, "result": written}));
            }
            Err(failure) => {
                lines.push(format!("{id}: {}", failure.message));
                let error = json!({"code": failure.code, "message": failure.message});
                items.push(json!({"id": id, "ok": false, "error": error}));
            }
        }
    }
    let failed = items.iter().any(|i| i["ok"] == false);
    let code = say_data(json, &json!({"items": items}), &lines.join("\n"));
    // bulkExit: 2 when any item failed.
    Some(if failed { ExitCode::from(2) } else { code })
}

/// inspect.ts `archive`: a live session stopped first, then `archivedAt` set (kept when set).
pub(crate) fn archived(
    call: &Call,
    id: &str,
) -> Result<Map<String, Value>, crate::cli::output::Failure> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let found = crate::sessions::record::store::record(Path::new(&dir), id)?;
    if found.get("archivedAt").is_none() && found.get("endedAt").is_none() {
        let live = Value::Object(found);
        crate::sessions::end::stop::stoppable(call, &live)?;
        crate::sessions::end::stop::stop_session(call, Path::new(&dir), &live, true)?;
    }
    let now = crate::shared::state::now_iso();
    let written = crate::sessions::record::store::update(Path::new(&dir), id, |current| {
        let at = current
            .get("archivedAt")
            .cloned()
            .unwrap_or_else(|| json!(now));
        vec![("archivedAt", Some(at))]
    });
    match written {
        Some(Ok(written)) => Ok(written),
        Some(Err(message)) => Err(crate::cli::output::Failure::new("not_found", message)),
        None => Err(crate::profile::fresh::unchanged(
            &Path::new(&dir).join(format!("{id}.json")),
        )),
    }
}

/// `unarchive`: `archivedAt` cleared, the session left as it is; with --resume its conversation
/// reopened as a new session too (sessions/start/resume/mod.rs), or a warning saying why not.
fn unarchive(call: &Call) -> Option<ExitCode> {
    let id = call.arg("session");
    let (dir, found) = match record(call, id) {
        Ok(read) => read,
        Err(code) => return Some(code),
    };
    // --resume: what decides the original's settled before archivedAt is cleared.
    let resuming = if call.values.given("resume") {
        let config = match crate::profile::config::loaded(call) {
            Ok(config) => config,
            Err(code) => return Some(code),
        };
        let ctx = crate::sessions::start::launch::Ctx::new(call, config)?;
        Some(ctx)
    } else {
        None
    };
    let written =
        crate::sessions::record::store::update(Path::new(&dir), id, |_| vec![("archivedAt", None)]);
    let written = match updated(call, &dir, id, written) {
        Ok(written) => written,
        Err(code) => return Some(code),
    };
    let Some(ctx) = resuming else {
        return recorded(call, written, &format!("unarchived {id}"));
    };
    let mut data = written;
    let (said, warning) = match crate::sessions::start::resume::resume(call, &ctx, &found)? {
        Ok((resumed, _, warning)) => {
            let resumed_id = resumed.get("id").and_then(Value::as_str);
            let said = format!(
                "unarchived {id}, resumed as {}",
                resumed_id.unwrap_or_default()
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

/// Only change where the existing conversation appears. A repeat is harmless.
pub fn extract_ask(call: &Call) -> Option<ExitCode> {
    let id = call.arg("session");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let written =
        crate::sessions::record::store::update(Path::new(&dir), id, |_| vec![("apiAsk", None)]);
    match updated(call, &dir, id, written) {
        Ok(row) => recorded(call, row, &format!("moved {id} to Sessions")),
        Err(code) => Some(code),
    }
}

/// `mesa rename <session> <name>` (inspect.ts `rename`, edits.ts `renameSession`): the name
/// trimmed onto the record; its spec has no kind, so no receipt. --auto names it with its agent
/// (sessions/native/auto_name.rs).
pub fn rename(call: &Call) -> Option<ExitCode> {
    let id = call.arg("session");
    let name = call.one("name");
    if call.values.given("auto") == name.is_some() {
        return Some(crate::cli::output::usage_error(
            call.json,
            "pass either a name or --auto",
        ));
    }
    let Some(name) = name else {
        return crate::sessions::native::auto_name::answer(call, id);
    };
    // sessionName runs before the record is read.
    let name = crate::shared::formats::schema::js_trim(name);
    if name.is_empty() {
        return Some(crate::cli::output::usage_error(
            call.json,
            "the name is empty",
        ));
    }
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let written = crate::sessions::record::store::update(Path::new(&dir), id, |_| {
        vec![("name", Some(json!(name)))]
    });
    let written = match updated(call, &dir, id, written) {
        Ok(written) => written,
        Err(code) => return Some(code),
    };
    let text = format!("renamed {id} to {name}");
    recorded(call, written, &text)
}

/// `mesa progress` (inspect.ts `progress`, record/edits.ts `setProgress`): the one-line progress
/// line on the session's card (PROGRESS_MAX), or cleared; the record as its agent reads it.
pub fn progress(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let given = call.values.value("session").map(str::to_owned);
    // cli/checks.rs refused a call with neither the session nor a window.
    let id = given
        .or_else(crate::profile::context::window_id)
        .unwrap_or_default();
    let line = match call.one("text") {
        Some(text) => {
            let line = crate::shared::text::untrusted::short(text, 120).unwrap_or_default();
            if line.is_empty() {
                return Some(crate::cli::output::usage_error(
                    json,
                    "the progress line is empty",
                ));
            }
            Some(json!({"text": line, "at": crate::shared::state::now_iso()}))
        }
        None => None,
    };
    if let Some(code) = crate::sessions::record::lookups::session(call, &id) {
        return Some(code);
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let written =
        crate::sessions::record::store::update(Path::new(&dir), &id, |_| vec![("progress", line)]);
    let written = match updated(call, &dir, &id, written) {
        Ok(written) => written,
        Err(code) => return Some(code),
    };
    let shown = written
        .get("progress")
        .and_then(|p| p["text"].as_str())
        .unwrap_or("cleared");
    let text = format!("session {id} progress: {shown}");
    // agentReads(): an agent in this profile's session window reads its own view.
    let profile = crate::profile::context::current(call);
    let agent = matches!(
        crate::sessions::record::store::caller(&profile, Path::new(&dir)),
        Some((Some(_), _))
    );
    let data = if agent {
        crate::sessions::start::open::agent_record(written)
    } else {
        written
    };
    Some(say_data(json, &Value::Object(data), &text))
}

/// recordedOutput of an action with no receipt: its record, `receipt: null`.
fn recorded(call: &Call, mut written: Map<String, Value>, text: &str) -> Option<ExitCode> {
    written.insert("receipt".into(), Value::Null);
    Some(say_data(call.json, &Value::Object(written), text))
}

/// window/resize.ts `resizeSession`: the session's tmux window sized to `cols` x `rows`, then
/// its `window-size` handed back to tmux (backend.ts `resizeWindow`).
fn resize(call: &Call) -> Option<ExitCode> {
    const MAX_CELLS: f64 = 10_000.0;
    let id = call.arg("session");
    let (cols, rows) = (call.arg("cols"), call.arg("rows"));
    for (name, n) in [("cols", cols), ("rows", rows)] {
        let n: f64 = crate::shared::formats::schema::js_trim(n)
            .parse()
            .unwrap_or(f64::NAN);
        if !(n.fract() == 0.0 && (1.0..=MAX_CELLS).contains(&n)) {
            let message = format!("{name} must be a whole number from 1 to 10000");
            return Some(crate::cli::output::usage_error(call.json, &message));
        }
    }
    let found = match record(call, id) {
        Ok((_, found)) => found,
        Err(code) => return Some(code),
    };
    let target = (
        found["tmux"]["session"].as_str().unwrap_or_default(),
        found["tmux"]["window"].as_str().unwrap_or_default(),
    );
    let cols = crate::prs::reach::number(cols);
    let rows = crate::prs::reach::number(rows);
    let (x, y) = (
        crate::shared::formats::js_json::number_text(cols),
        crate::shared::formats::js_json::number_text(rows),
    );
    let exact = crate::sessions::window::tmux::exact(target.0, target.1);
    let socket = crate::sessions::window::tmux::socket(call).unwrap_or_default();
    let rest = [
        "-x",
        &x,
        "-y",
        &y,
        ";",
        "set-option",
        "-w",
        "-t",
        &exact,
        "-u",
        "window-size",
    ];
    if let Err(failed) =
        crate::sessions::window::tmux::on_window(&socket, target, "resize-window", &rest)
    {
        return Some(failed.print(call.json));
    }
    let label = format!("{}:{}", target.0, target.1);
    let data = json!({"session": id, "target": label, "cols": crate::shared::formats::js_json::number(cols), "rows": crate::shared::formats::js_json::number(rows)});
    let text = format!("resized {label} to {x}x{y}");
    Some(say_data(call.json, &data, &text))
}

/// `mesa interrupt`: a session's agent stopped mid-turn, a Structured one
/// through its host's socket and a Terminal one with Esc in its window.
fn interrupt(call: &Call) -> Option<ExitCode> {
    use crate::cli::output::{fail, usage_error};
    let id = call.arg("session");
    let found = match record(call, id) {
        Ok((_, found)) => found,
        Err(code) => return Some(code),
    };
    let text = |k: &str| found.get(k).and_then(Value::as_str);
    let agent = text("agent").unwrap_or_default();
    if text("kind") != Some("interactive") || crate::agents::command::binary(agent).is_none() {
        let message = format!("session {id} runs no agent");
        return Some(usage_error(call.json, &message));
    }
    if let Err(why) = interrupt_turn(call, &Value::Object(found)) {
        let message = format!("session {id}: {why}");
        return Some(fail(call.json, "agent_unavailable", &message));
    }
    let data = json!({"session": id, "interrupted": true, "receipt": null});
    Some(say_data(
        call.json,
        &data,
        &format!("Interrupted {id}'s agent"),
    ))
}

/// A Structured session's agent stopped mid-turn through its host's socket, or why it was not.
pub(crate) fn interrupt_host(call: &Call, id: &str) -> Result<(), String> {
    let socket =
        Path::new(&crate::profile::context::path_of(call, "hosts")).join(format!("{id}.sock"));
    match crate::sessions::host::client::ask(&socket, "{\"type\":\"interrupt\"}") {
        None | Some(Value::Null) => Err("its host does not answer".into()),
        Some(reply) if !crate::shared::formats::js_json::truthy(&reply["ok"]) => {
            Err(crate::sessions::host::client::js_string(&reply["error"]))
        }
        Some(_) => Ok(()),
    }
}

/// The turn of session `r`'s agent stopped, as Esc does in its terminal, or why it was not.
pub(crate) fn interrupt_turn(call: &Call, r: &Value) -> Result<(), String> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    if r["view"] == "structured" {
        return interrupt_host(call, &text(&r["id"]));
    }
    let socket = crate::sessions::window::tmux::socket(call).ok_or("no profile")?;
    let (session, window) = (text(&r["tmux"]["session"]), text(&r["tmux"]["window"]));
    crate::sessions::window::tmux::on_window(&socket, (&session, &window), "send-keys", &["Escape"])
        .map(|_| ())
        .map_err(|failed| failed.message)
}

/// `mesa awake` with no mode: sessions.keepAwake, whether it wants the Mac awake, and how many of
/// the board's Mesa sessions work now. A mode to set is config's write, the original's.
fn awake(call: &Call) -> Option<ExitCode> {
    const MODES: [&str; 3] = ["off", "on", "working"];
    if let Some(mode) = call.one("mode")
        && !MODES.contains(&mode)
    {
        let message = format!("mode must be {}", MODES.join(", "));
        return Some(crate::cli::output::usage_error(call.json, &message));
    }
    // config.set, config.get, then the board, as core runs them. A board look that is the
    // original's after the set runs it again, which writes the same file: the set is idempotent.
    if let Some(mode) = call.one("mode")
        && let Err(code) = crate::profile::config_set::set(call, "sessions.keepAwake", json!(mode))
    {
        return Some(code);
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // ConfigSchema's default.
    let mode = config["sessions"]["keepAwake"]
        .as_str()
        .unwrap_or("off")
        .to_owned();
    let rows = match crate::sessions::board::list::empty(call) {
        Some(()) => Vec::new(),
        None => match crate::sessions::board::look::rows(call, "board")? {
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
