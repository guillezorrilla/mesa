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
        "unarchive" if !call.values.given("resume") => unarchive(call),
        "stop" if !call.values.given("descendants") => stop(call),
        "interrupt" => interrupt(call),
        "prompt" => prompt(call),
        "panel" => panel(call),
        "awake" => awake(call),
        "sleep" => sleep(call),
        _ => None,
    }
}

/// labels.ts NO_OUTPUT_LOG.
const NO_OUTPUT_LOG: &str = "it has not started, or config sessions.log was off when it did, or it started before Mesa kept output logs";
/// output-log.ts: a log past MAX_BYTES is cut when read (the original's to do); a tail reads
/// TAIL_BYTES of its end first.
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const TAIL_BYTES: u64 = 64 * 1024;

/// The session's record as store.get reads it; `None` when it does not read here.
fn record(call: &Call, id: &str) -> Option<(String, Map<String, Value>)> {
    let dir = crate::profile::path(call, "sessions")?;
    let found = crate::records::get(Path::new(&dir), id)?;
    Some((dir, found))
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
        let file = Path::new(&crate::profile::path(call, "journals")?).join(format!("{id}.jsonl"));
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

/// output-log.ts `outputTail`: a log too big is cut first, which is left to the original.
fn output_tail(file: &Path, tail: Option<usize>) -> Option<Vec<String>> {
    let size = fs::metadata(file).ok()?.len();
    if size > MAX_BYTES {
        return None;
    }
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
    plain_text(raw)
        .split('\n')
        .map(|l| l.trim_end_matches(crate::schema::is_js_space))
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// terminal-text.ts `plainText`: ECMA-48 escape sequences dropped, a carriage return (and the
/// newline after it) one line break, and the control characters but tab and newline dropped.
fn plain_text(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut kept = String::with_capacity(raw.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\u{1b}'
            && let Some(end) = sequence(&chars, i)
        {
            i = end;
            continue;
        }
        kept.push(chars[i]);
        i += 1;
    }
    kept.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !matches!(*c, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}'))
        .collect()
}

/// Where SEQUENCE's match at `at` (an escape) ends: a CSI, then a string sequence up to its
/// terminator, then a short escape; none when no alternative matches.
fn sequence(c: &[char], at: usize) -> Option<usize> {
    let within = |i: usize, lo: char, hi: char| c.get(i).is_some_and(|x| (lo..=hi).contains(x));
    let run = |mut i: usize, lo: char, hi: char| {
        while within(i, lo, hi) {
            i += 1;
        }
        i
    };
    if c.get(at + 1) == Some(&'[') {
        let i = run(run(at + 2, '0', '?'), ' ', '/');
        if within(i, '@', '~') {
            return Some(i + 1);
        }
    }
    if c.get(at + 1).is_some_and(|x| "]PX^_".contains(*x)) {
        let mut i = at + 2;
        while c
            .get(i)
            .is_some_and(|x| !matches!(*x, '\u{7}' | '\u{1b}' | '\n'))
        {
            i += 1;
        }
        return Some(match (c.get(i), c.get(i + 1)) {
            (Some('\u{7}'), _) => i + 1,
            (Some('\u{1b}'), Some('\\')) => i + 2,
            _ => i,
        });
    }
    let i = run(at + 1, ' ', '/');
    within(i, '0', '~').then_some(i + 1)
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
        return None;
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

/// `unarchive` without --resume: `archivedAt` cleared, the session left as it is.
fn unarchive(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let (dir, _) = record(call, id)?;
    let written =
        crate::records::update(Path::new(&dir), id, |_| vec![("archivedAt", None)])?.ok()?;
    recorded(call, written, &format!("unarchived {id}"))
}

/// recordedOutput of an action with no receipt: its record, `receipt: null`.
fn recorded(call: &Call, mut written: Map<String, Value>, text: &str) -> Option<ExitCode> {
    written.insert("receipt".into(), Value::Null);
    Some(say_data(call.json, &Value::Object(written), text))
}

/// `stop` of a session already over: nothing changes, so no receipt. One a session's agent asks
/// about (agentReads) is shown in the agent's view, which the original gives.
fn stop(call: &Call) -> Option<ExitCode> {
    if crate::profile::window_id().is_some() {
        return None;
    }
    let id = call.one("session")?;
    let (_, mut found) = record(call, id)?;
    found.get("endedAt")?;
    found.insert("outcome".into(), json!("already-ended"));
    recorded(call, found, &format!("session {id} had already ended"))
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
    let reply = match ask_host(&socket, "{\"type\":\"interrupt\"}") {
        None | Some(Value::Null) => return unavailable("its host does not answer"),
        Some(reply) => reply,
    };
    if !truthy(&reply["ok"]) {
        return unavailable(&js_string(&reply["error"]));
    }
    let data = json!({"session": id, "interrupted": true, "receipt": null});
    Some(say_data(
        call.json,
        &data,
        &format!("Interrupted {id}'s agent"),
    ))
}

/// socket.ts `askHost`: none when no host listens (nothing was sent), else its reply, or why it
/// gave none (`unsure`: the request went out).
fn ask_host(path: &Path, request: &str) -> Option<Value> {
    use std::io::Write;
    use std::time::{Duration, Instant};
    const WAIT: Duration = Duration::from_millis(5000);
    let mut socket = std::os::unix::net::UnixStream::connect(path).ok()?;
    let lost = |error: &str| Some(json!({"ok": false, "error": error, "unsure": true}));
    if socket.set_read_timeout(Some(WAIT)).is_err()
        || socket.write_all(format!("{request}\n").as_bytes()).is_err()
    {
        return lost("the host connection broke");
    }
    let mut got: Vec<u8> = Vec::new();
    let mut last = Instant::now();
    let mut chunk = [0u8; 4096];
    loop {
        match socket.read(&mut chunk) {
            Ok(0) => {
                // Closed with no line: the idle timer still runs out.
                std::thread::sleep(WAIT.saturating_sub(last.elapsed()));
                return lost("the host did not answer");
            }
            Ok(n) => {
                last = Instant::now();
                got.extend_from_slice(&chunk[..n]);
                if let Some(end) = got.iter().position(|b| *b == b'\n') {
                    let line = String::from_utf8_lossy(&got[..end]).into_owned();
                    return Some(match crate::js_json::parse(&line) {
                        Some(Some(reply)) => reply,
                        _ => {
                            json!({"ok": false, "error": "the host replied with something other than JSON"})
                        }
                    });
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return lost("the host did not answer");
            }
            Err(_) => return lost("the host connection broke"),
        }
    }
}

/// A template literal's `${value}` of a JSON value.
fn js_string(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => crate::js_json::compact(v),
        Value::Array(items) => items
            .iter()
            .map(|i| {
                if i.is_null() {
                    String::new()
                } else {
                    js_string(i)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// tmux.findWindow of record `r`'s window: `Some(None)` when it has none; `None` when tmux is not
/// there to ask, or does not answer.
pub(crate) fn pane(call: &Call, r: &Value) -> Option<Option<Value>> {
    let socket = format!("mesa-{}", crate::profile::name(call)?);
    let session = r["tmux"]["session"].as_str()?;
    match crate::tmux::list_windows(&socket, Some(session))? {
        crate::tmux::Listed::Missing => None,
        crate::tmux::Listed::Rows(rows) => Some(
            rows.into_iter()
                .find(|w| w["window"] == r["tmux"]["window"]),
        ),
    }
}

/// Whether record `r` has no live window (`None` unsure), and core's `sessionEnded` to say so.
fn ended_window(call: &Call, r: &Value) -> Option<Option<ExitCode>> {
    let pane = pane(call, r)?;
    let gone = pane.is_none_or(|p| p["dead"] == true);
    Some(gone.then(|| {
        let details = json!({"safeNoSend": true});
        crate::output::fail_with(
            call.json,
            "not_found",
            "session ended; use mesa resume",
            Some(details),
        )
    }))
}

/// pending.ts `pendingPrompt`'s refusals: a plain terminal, a skill run, a session with no live
/// window. A live pane's prompt, read by its agent's reader, and a Structured session's are the
/// original's.
fn prompt(call: &Call) -> Option<ExitCode> {
    use crate::output::usage_error;
    let id = call.one("session")?;
    let (_, found) = record(call, id)?;
    let r = Value::Object(found);
    if r["view"] == "structured" {
        return None;
    }
    if r["agent"] == "terminal" {
        let message = format!("session {id} is a plain terminal; it waits on no agent prompt");
        return Some(usage_error(call.json, &message));
    }
    if r["kind"] == "run" {
        let message = format!(
            "session {id} is a skill run (mesa run), which waits on no prompt: its agent reads no input and ends by itself"
        );
        return Some(usage_error(call.json, &message));
    }
    ended_window(call, &r)?
}

/// window/panel.ts `sessionPanel` for a session that is over or has no live window.
fn panel(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let (_, found) = record(call, id)?;
    let r = Value::Object(found);
    if r.get("endedAt").is_some() {
        let details = json!({"safeNoSend": true});
        return Some(crate::output::fail_with(
            call.json,
            "not_found",
            "session ended; use mesa resume",
            Some(details),
        ));
    }
    ended_window(call, &r)?
}

/// `mesa awake` with no mode: sessions.keepAwake, whether it wants the Mac awake, and how many of
/// the board's Mesa sessions work now. A mode to set is config's write, the original's.
fn awake(call: &Call) -> Option<ExitCode> {
    const MODES: [&str; 3] = ["off", "on", "working"];
    if let Some(mode) = call.one("mode") {
        if !MODES.contains(&mode) {
            let message = format!("mode must be {}", MODES.join(", "));
            return Some(crate::output::usage_error(call.json, &message));
        }
        return None;
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let mode = config["sessions"]["keepAwake"].as_str()?.to_owned();
    let rows = match crate::board::empty(call) {
        Some(()) => Vec::new(),
        None => crate::board_look::rows(call, "board")?,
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

/// `mesa sleep` when no session may sleep (sessions/end/sleep.ts `sleepBlocker` on each): with
/// sleep off, or none finished, read and idle long enough. Putting one to sleep quits its agent,
/// which is the original's.
fn sleep(call: &Call) -> Option<ExitCode> {
    let config = crate::config::load(Path::new(&crate::profile::path(call, "config")?))?;
    let minutes = config
        .as_ref()
        .map_or(Some(0.0), |c| c["sessions"]["sleepAfterMinutes"].as_f64())?;
    let none = || {
        let data = json!({"slept": []});
        Some(say_data(call.json, &data, "no session to put to sleep"))
    };
    if minutes <= 0.0 {
        return none();
    }
    let dir = crate::profile::path(call, "sessions")?;
    let records: Vec<Value> = crate::records::readable(Path::new(&dir))?
        .into_iter()
        .map(Value::Object)
        .collect();
    let socket = format!("mesa-{}", crate::profile::name(call)?);
    let crate::tmux::Listed::Rows(windows) = crate::tmux::list_windows(&socket, None)? else {
        return None;
    };
    let running: Vec<String> = windows
        .iter()
        .filter(|w| w["dead"] != true)
        .map(|w| {
            format!(
                "{}:{}",
                w["project"].as_str().unwrap_or_default(),
                w["window"].as_str().unwrap_or_default()
            )
        })
        .collect();
    let parents = crate::board_look::parents_now(&records);
    let now = crate::state::now_ms();
    let shown = call.values.value("shown").filter(|s| !s.is_empty());
    for r in &records {
        let label = format!(
            "{}:{}",
            r["tmux"]["session"].as_str()?,
            r["tmux"]["window"].as_str()?
        );
        let children: Vec<&Value> = records
            .iter()
            .zip(&parents)
            .filter(|(_, (_, parent))| parent.as_deref() == r["id"].as_str())
            .map(|(c, _)| c)
            .collect();
        let idle = now - crate::schema::iso_ms(r["lastState"]["at"].as_str()?)?;
        let may = r["kind"] == "interactive"
            && (r["agent"] == "claude" || r["agent"] == "codex")
            && !truthy(&r["background"])
            && truthy(&r["agentSessionId"])
            && !truthy(&r["endedAt"])
            && !truthy(&r["sleeping"])
            && running.contains(&label)
            && (r["lastState"]["state"] == "idle" || r["lastState"]["state"] == "done")
            && !truthy(&r["unread"])
            && shown != r["id"].as_str()
            && !children
                .iter()
                .any(|c| !truthy(&c["endedAt"]) && !truthy(&c["sleeping"]))
            && idle as f64 >= minutes * 60_000.0;
        if may {
            return None;
        }
    }
    none()
}

/// JavaScript's truthiness of a record field.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_a_host_as_core_does() {
        use std::io::{BufRead, Write};
        let path = Path::new("target/ask-host-test.sock");
        let _ = fs::remove_file(path);
        let listener = std::os::unix::net::UnixListener::bind(path).unwrap();
        let host = std::thread::spawn(move || {
            for reply in ["{\"ok\":true}\n", "nope\n"] {
                let (stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                std::io::BufReader::new(&stream)
                    .read_line(&mut line)
                    .unwrap();
                assert_eq!(line, "{\"type\":\"interrupt\"}\n");
                (&stream).write_all(reply.as_bytes()).unwrap();
            }
        });
        let ask = || ask_host(path, "{\"type\":\"interrupt\"}").unwrap();
        assert_eq!(ask(), json!({"ok": true}));
        assert_eq!(
            ask()["error"],
            "the host replied with something other than JSON"
        );
        host.join().unwrap();
        let _ = fs::remove_file(path);
        assert_eq!(ask_host(Path::new("target/no-host.sock"), "{}"), None);
    }

    #[test]
    fn plain_text_drops_sequences_as_core_does() {
        let raw = "\u{1b}[1;31mred\u{1b}[0m x\r\ny\rz\u{1b}]0;title\u{7}t\u{1b}(Bq\u{1b}[?zw\u{1b}Pdcs\u{1b}\\e\u{1}";
        assert_eq!(plain_text(raw), "red x\ny\nztqwe");
        assert_eq!(plain_lines("a  \n\n b \t\n"), vec!["a", " b"]);
    }
}
