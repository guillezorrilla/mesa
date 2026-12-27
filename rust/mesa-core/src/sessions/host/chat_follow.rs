//! `mesa chat --follow` (sessions/host/live-chat.ts `followChat`, commands/chat.ts `runRequest`,
//! sessions/host/follow-actions.ts `followedSession`): the chat as one JSON line, then for a
//! Structured session each item that is new or changed, its suggestion and the prompt its agent
//! waits on, until stdin closes or its host ends. A request line on stdin runs one of the chat's
//! actions for the session and prints its envelope back.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{ExitCode, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::shared::formats::js_json::compact;

/// How often a follow looks at the journal again, and asks whether the host still runs.
const FOLLOW_MS: u64 = 50;
const PING_MS: u64 = 1000;

/// FOLLOW_ACTIONS: the commands a follow runs, by their words.
const FOLLOW_ACTIONS: &[&[&str]] = &[
    &["chat", "--action"],
    &["send"],
    &["answer"],
    &["interrupt"],
    &["prompt"],
    &["sessions", "model"],
    &["sessions", "mode"],
    &["sessions", "controls"],
    &["sessions", "config"],
];

/// One line on stdout, whole.
fn emit(line: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(format!("{}\n", compact(line)).as_bytes());
    let _ = out.flush();
}

/// `followedSession`: the session `argv` acts on when it is one of the follow's actions.
fn followed_session(argv: &[String]) -> Option<&str> {
    let words = match argv.first() {
        Some(first) if first == "--json" => &argv[1..],
        _ => argv,
    };
    let end = words.iter().position(|w| w == "--")?;
    FOLLOW_ACTIONS
        .iter()
        .any(|name| {
            name.iter()
                .enumerate()
                .all(|(i, w)| words.get(i).is_some_and(|x| x == w))
        })
        .then(|| words.get(end + 1).map(String::as_str))?
}

/// `io.run`: `mesa --json <words>` as its own process (the original runs it in-process, with no
/// stdin), its envelope as JSON.parse reads it.
/// shortcut: a child the front door hands to the original may be forwarded to the app's command
/// socket, where the in-process run is not; run the call in this process once calls can be.
fn run(words: &[String], input: Option<&str>) -> Value {
    let ran = crate::shared::self_path::exe()
        .ok_or(std::io::ErrorKind::NotFound.into())
        .and_then(|me| {
            let mut child = std::process::Command::new(me)
                .arg("--json")
                .args(words)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            if let Some(input) = input
                && let Some(mut stdin) = child.stdin.take()
            {
                let _ = stdin.write_all(input.as_bytes());
            }
            child.wait_with_output()
        });
    let internal =
        |message: &str| json!({"ok": false, "error": {"code": "internal", "message": message}});
    match ran {
        Ok(out) => {
            match crate::shared::formats::js_json::parse(&String::from_utf8_lossy(&out.stdout)) {
                Some(Some(reply)) => reply,
                _ => internal("SyntaxError: Unexpected end of JSON input"),
            }
        }
        Err(e) => internal(&e.to_string()),
    }
}

/// `runRequest`: the reply to one request line, none for a line that is no request.
fn request(line: &str, session: &str) -> Option<Value> {
    let request = crate::shared::formats::js_json::parse(line)??;
    if request.get("type").and_then(Value::as_str) != Some("run") {
        return None;
    }
    let id = request.get("id")?.as_str()?;
    let words: Vec<String> = request
        .get("argv")?
        .as_array()?
        .iter()
        .map(crate::sessions::host::client::js_string)
        .collect();
    let reply = if followed_session(&words) == Some(session) {
        run(&words, request["stdin"].as_str())
    } else {
        let message = format!("a chat's follow runs only {session}'s chat actions");
        json!({"ok": false, "error": {"code": "usage", "message": message}})
    };
    Some(json!({"type": "reply", "id": id, "reply": reply}))
}

/// Reads stdin's lines as readline does (\n, \r\n or \r), each request answered on its own
/// thread, and clears `open` once stdin closes.
fn serve(session: String, open: Arc<AtomicBool>) {
    let answer = |bytes: &[u8]| {
        let line = String::from_utf8_lossy(bytes).into_owned();
        let session = session.clone();
        std::thread::spawn(move || {
            if let Some(reply) = request(&line, &session) {
                emit(&reply);
            }
        });
    };
    let mut line = Vec::new();
    let mut after_cr = false;
    let mut stdin = std::io::stdin().lock();
    let mut chunk = [0u8; 8192];
    while let Ok(n @ 1..) = stdin.read(&mut chunk) {
        for &b in &chunk[..n] {
            match b {
                b'\n' if after_cr => {}
                b'\n' | b'\r' => answer(&std::mem::take(&mut line)),
                _ => line.push(b),
            }
            after_cr = b == b'\r';
        }
    }
    if !line.is_empty() {
        answer(&line);
    }
    open.store(false, Ordering::SeqCst);
}

/// `mesa chat <session> --follow`. What core's follow throws before its first line (a folder
/// refused, a transcript that does not read) is said as `mesa chat` says it.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let id = call.arg("session").to_owned();
    let read = match crate::sessions::native::chat::read(call)? {
        Ok(read) => read,
        Err(code) => return Some(code),
    };
    let mut first = Map::new();
    first.insert("type".into(), json!("chat"));
    first.extend(read.data.as_object().cloned().unwrap_or_default());
    let record = read.record;
    if record.get("view") != Some(&json!("structured")) {
        emit(&Value::Object(first));
        return Some(ExitCode::SUCCESS);
    }
    let folder = match crate::sessions::host::live_chat::folder(call, &record)? {
        Ok(folder) => folder,
        Err(code) => return Some(code),
    };
    // The record schema requires an agent.
    let agent = record
        .get("agent")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let file = crate::sessions::host::session::journal_file(call, &id);
    let socket =
        Path::new(&crate::profile::context::path_of(call, "hosts")).join(format!("{id}.sock"));
    let sessions = crate::profile::context::path_of(call, "sessions");
    let record = Value::Object(record);
    emit(&Value::Object(first));
    let open = Arc::new(AtomicBool::new(true));
    std::thread::spawn({
        let (id, open) = (id.clone(), open.clone());
        move || serve(id, open)
    });
    let mut shown = read.data["messages"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut suggested = read.data.get("suggestion").cloned().unwrap_or(Value::Null);
    let mut asked = "null".to_owned();
    let (mut hosted, mut size, mut pinged) = (false, None, 0);
    let mut activity = read.data.get("activity").cloned().unwrap_or_default();
    // Empty, so the first ping looks again: an item may have changed since the read.
    let mut changed = Vec::new();
    // The first look always runs: the original checks `open` before stdin is read at all.
    let mut first_look = true;
    let queue_file = crate::sessions::input::chat::path(call, &id);
    let mut queue = read.data.get("queue").cloned().unwrap_or_else(|| json!([]));
    let mut queue_time = None;
    while std::mem::take(&mut first_look) || open.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(FOLLOW_MS));
        let modified = std::fs::metadata(&queue_file)
            .and_then(|m| m.modified())
            .ok();
        if modified != queue_time
            && let Ok(next) = crate::sessions::input::chat::queue(&queue_file)
        {
            queue_time = modified;
            if next != queue {
                queue = next;
                emit(&json!({"type":"queue","queue":queue}));
            }
        }
        // The journal only grows: it is read again, and folded, only when it has.
        let now = std::fs::metadata(&file).map_or(0, |m| m.len());
        if size != Some(now) {
            size = Some(now);
            let Some(text) = crate::sessions::host::session::read_journal(&file) else {
                break;
            };
            let lines = crate::sessions::host::session::journal_lines(&text);
            let Some((items, suggestion)) =
                crate::sessions::host::live_chat::folded(&lines, &folder, &agent, &read.history)
            else {
                break;
            };
            // A streamed reply can settle as a commentary step, or a mid-turn prompt
            // can precede it. Item upserts alone cannot remove or reorder old rows.
            let reset = shown.len() > items.len()
                || shown.iter().zip(&items).any(|(a, b)| a["id"] != b["id"]);
            if reset {
                let mut chat = json!({"type":"chat","count":items.len(),"messages":items,"more":read.data["more"]});
                chat["queue"] = queue.clone();
                for key in ["profile", "delivery"] {
                    chat[key] = read.data[key].clone();
                }
                if !activity.is_null() {
                    chat["activity"] = activity.clone();
                }
                if let Some(text) = &suggestion {
                    chat["suggestion"] = json!(text);
                }
                emit(&chat);
            } else {
                for (index, item) in items.iter().enumerate() {
                    if shown.get(index) != Some(item) {
                        emit(&json!({"type": "item", "item": item}));
                    }
                }
            }
            shown = items;
            let suggestion = suggestion.map_or(Value::Null, Value::from);
            if suggestion != suggested {
                emit(&json!({"type": "suggestion", "text": suggestion}));
            }
            suggested = suggestion;
            let Some(prompt) =
                crate::sessions::host::structured::journal_prompt(&lines, &id, &agent)
            else {
                break;
            };
            let prompt = prompt.unwrap_or(Value::Null);
            let waiting = compact(&prompt);
            if waiting != asked {
                emit(&json!({"type": "prompt", "prompt": prompt}));
            }
            asked = waiting;
        }
        pinged += FOLLOW_MS;
        if pinged < PING_MS {
            continue;
        }
        pinged = 0;
        let now = activity_changed(call);
        if record.get("bot").is_some() && now != changed {
            changed = now;
            let more = read.data["more"] == json!(true);
            let look = crate::bots::items::home_activity::of(call, &record, &shown, more);
            if let Ok(Some(look)) = look
                && activity != json!(look)
            {
                activity = json!(look);
                emit(&json!({"type": "activity", "activity": activity}));
            }
        }
        if crate::sessions::host::client::ask(&socket, r#"{"type":"ping"}"#).is_some() {
            hosted = true;
        } else if hosted || ended(&sessions, &id) || !window_alive(call, &record) {
            break;
        }
    }
    emit(&json!({"type": "end"}));
    Some(ExitCode::SUCCESS)
}

/// When each file a bot's Home activity is made from last changed.
fn activity_changed(call: &Call) -> Vec<Option<std::time::SystemTime>> {
    let files = crate::bots::items::home_activity::FILES.iter();
    files
        .map(|file| {
            let file = crate::profile::context::path_of(call, file);
            std::fs::metadata(file).and_then(|m| m.modified()).ok()
        })
        .collect()
}

/// Whether the session's record says it ended; a record gone ends the follow too.
fn ended(sessions: &str, id: &str) -> bool {
    crate::sessions::record::store::get(Path::new(sessions), id).is_none_or(|r| {
        r.get("endedAt")
            .is_some_and(crate::shared::formats::js_json::truthy)
    })
}

/// LiveChatDeps.windowAlive: its window still runs a process; tmux not answering counts as not.
fn window_alive(call: &Call, record: &Value) -> bool {
    matches!(crate::sessions::window::tmux::find_window(call, record), Some(Some(pane)) if pane["dead"] != json!(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_only_its_actions() {
        let w = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            followed_session(&w(&["send", "--no-from", "--", "a1", "x"])),
            Some("a1")
        );
        assert_eq!(
            followed_session(&w(&["--json", "sessions", "mode", "--", "b2"])),
            Some("b2")
        );
        assert_eq!(followed_session(&w(&["rename", "--", "a1"])), None);
        assert_eq!(followed_session(&w(&["send", "a1"])), None);
        assert_eq!(followed_session(&w(&["send", "--"])), None);
        let refused = request(
            r#"{"type":"run","id":"r","argv":["rename","--","a1"]}"#,
            "a1",
        )
        .unwrap();
        assert_eq!(refused["reply"]["error"]["code"], "usage");
        assert!(request("not json", "a1").is_none());
        assert!(request(r#"{"type":"x","id":"r","argv":[]}"#, "a1").is_none());
    }
}
