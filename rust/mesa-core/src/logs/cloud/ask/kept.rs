//! Ask's kept conversations and streamed answers (logs/ask-history.ts `readAsks`, ask-stream.ts
//! `streamedAnswer`): `logs asks` and `logs asking`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail_with, say_data};
use crate::logs::cloud::config::view_fields;
use crate::shared::formats::schema::*;

/// How many conversations are kept (ask-history.ts `KEPT`).
const KEPT: usize = 20;

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs asks" => {
            let asks = read_asks(Path::new(&crate::profile::context::path_of(
                call,
                "cloudAsks",
            )));
            let text: Vec<String> = asks
                .iter()
                .map(|a| {
                    let questions: Vec<&str> = a["turns"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|t| t["question"].as_str().unwrap_or_default())
                        .collect();
                    format!(
                        "{} {}",
                        a["id"].as_str().unwrap_or_default(),
                        questions.join(" / ")
                    )
                })
                .collect();
            let text = if text.is_empty() {
                "no Asks yet".into()
            } else {
                text.join("\n")
            };
            Some(say_data(call.json, &json!({"asks": asks}), &text))
        }
        // "logs asking", the other name cli/dispatch.rs routes here.
        _ => {
            let token = call.arg("token");
            if let Err(refused) = token_refusal(call, token) {
                return Some(refused);
            }
            let runs = crate::profile::context::path_of(call, "runs");
            let file = Path::new(&runs).join(format!("{token}.ask"));
            // existsSync, then readFileSync(file, 'utf8'): a file that does not read is Node's error.
            let read = |file: &Path| match file.exists() {
                false => Ok(String::new()),
                true => crate::shared::state::read_text(file),
            };
            let session = match read(&file) {
                Ok(text) => crate::shared::formats::schema::js_trim(&text).to_owned(),
                Err(failure) => return Some(failure.answer(call.json)),
            };
            let text = if session.is_empty() {
                String::new()
            } else {
                match read(&Path::new(&runs).join(format!("{session}.json"))) {
                    Ok(out) => claude_stream(&out),
                    Err(failure) => return Some(failure.answer(call.json)),
                }
            };
            let live = match session.is_empty() {
                true => json!({"session": null, "text": ""}),
                false => json!({"session": session, "text": text}),
            };
            let shown = if text.is_empty() {
                "no answer yet"
            } else {
                &text
            };
            Some(say_data(call.json, &live, shown))
        }
    }
}

/// `parseWith(STREAM_TOKEN, token, '--stream')`'s refusal of a token that is no stream token.
pub fn token_refusal(call: &Call, token: &str) -> Result<(), ExitCode> {
    if stream_token(token) {
        return Ok(());
    }
    let message = "a token of 8 to 64 letters, digits, _ or -";
    let details = json!({"issues": [{"path": "", "message": message}]});
    let full = format!("--stream: (root): {message}");
    Err(fail_with(call.json, "invalid_config", &full, Some(details)))
}

/// ask-stream.ts `STREAM_TOKEN`: `/^[\w-]{8,64}$/`.
pub fn stream_token(token: &str) -> bool {
    (8..=64).contains(&token.len())
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// agents/claude/result.ts `readClaudeStream`: the text deltas since the last message_start,
/// a subagent's left out. `None` where JSON.parse and serde_json could read a line apart.
pub fn claude_stream(stdout: &str) -> String {
    let mut text = String::new();
    for line in stdout.split('\n') {
        // A line that is no JSON is skipped, as readClaudeStream's catch does; one serde_json
        // cannot hold is no stream event Claude writes.
        let Some(Some(d)) = crate::shared::formats::js_json::parse(line) else {
            continue;
        };
        if d["type"] != "stream_event" {
            continue;
        }
        let Some(kind) = d["event"]["type"]
            .as_str()
            .filter(|_| d["event"].is_object())
        else {
            continue;
        };
        let delta = &d["event"]["delta"];
        if kind == "content_block_delta" && delta.is_object() && delta["type"] == "text_delta" {
            if !d["parent_tool_use_id"].is_string() {
                text.push_str(delta["text"].as_str().unwrap_or_default());
            }
        } else if kind == "message_start" {
            text.clear();
        }
    }
    text
}

/// ask-history.ts `AsksSchema` (turns checked non-empty by `read_asks`).
pub(crate) fn asks_schema() -> S {
    let filters = || {
        let mut f = view_fields(false);
        f.extend([
            ("since", opt(text())),
            ("trace", opt(text())),
            ("all", opt(Bool)),
        ]);
        obj(f)
    };
    let own = || {
        let pick = ["filter", "severity", "text", "fields", "services", "trace"];
        let mut all = view_fields(false);
        all.push(("trace", opt(text())));
        let picked = pick
            .iter()
            .filter_map(|k| {
                let at = all.iter().position(|(n, _)| n == k)?;
                let (name, s) = all.remove(at);
                Some((name, if matches!(s, Opt(_)) { s } else { opt(s) }))
            })
            .collect();
        obj(picked)
    };
    let query = Strip(vec![
        ("project", opt(text())),
        ("filter", text()),
        ("own", opt(own())),
    ]);
    let entry = Strip(vec![
        ("project", text()),
        ("id", text()),
        ("time", text()),
        ("severity", text()),
        ("service", Nullable(Box::new(text()))),
        ("message", text()),
        ("trace", Nullable(Box::new(text()))),
        ("fields", record(text())),
    ]);
    let any = || num(f64::NEG_INFINITY, f64::INFINITY);
    let turn = Strip(vec![
        ("at", text()),
        ("question", text()),
        ("query", filters()),
        ("answer", text()),
        ("cited", list(text())),
        ("queries", list(query)),
        ("session", text()),
        ("code", opt(text())),
        ("agent", opt(text())),
        ("model", opt(text())),
        ("durationMs", opt(any())),
        ("costUsd", opt(any())),
        ("entries", opt(list(entry))),
    ]);
    list(Strip(vec![("id", text()), ("turns", list(turn))]))
}

/// ask-history.ts `keepTurn`: `turn` added to conversation `id`, moved first, under the file's
/// lock, the oldest past KEPT gone; the conversation's id.
pub(super) fn keep_turn(file: &Path, id: &str, turn: Value) -> Option<String> {
    if let Some(dir) = file.parent() {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .ok()?;
    }
    crate::shared::state::locked(file, || {
        let kept = read_asks(file);
        let mut turns: Vec<Value> = kept
            .iter()
            .find(|a| a["id"] == id)
            .and_then(|a| a["turns"].as_array().cloned())
            .unwrap_or_default();
        turns.push(turn);
        let mut next = vec![json!({"id": id, "turns": turns})];
        next.extend(kept.into_iter().filter(|a| a["id"] != id));
        next.truncate(KEPT);
        let valid = parse(&asks_schema(), Some(&Value::Array(next)))??;
        let text = format!(
            "{}\n",
            crate::shared::formats::js_json::stringify(&valid, "  ")
        );
        let old = std::fs::read_to_string(file).ok();
        if old.as_deref() != Some(text.as_str()) {
            let mode = match &old {
                None => 0o600,
                Some(_) => {
                    std::os::unix::fs::PermissionsExt::mode(
                        &std::fs::metadata(file).ok()?.permissions(),
                    ) & 0o777
                }
            };
            crate::shared::state::write_atomic(file, text.as_bytes(), mode)?;
        }
        Some(id.to_owned())
    })?
}

/// ask-history.ts `readAsks` (`readCache`): the kept conversations, newest first; none when the
/// file is missing, and none when it does not read, which removes it.
pub fn read_asks(file: &Path) -> Vec<Value> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        // readCache: a cache that does not read is removed and read as none.
        Err(_) => {
            let _ = std::fs::remove_file(file);
            return Vec::new();
        }
    };
    // readFileSync(file, 'utf8'): bytes that are not UTF-8 read as U+FFFD. A value serde_json
    // cannot hold (a number past f64, nesting past its depth) the schema refuses too.
    let parsed =
        crate::shared::formats::js_json::parse_strings(&String::from_utf8_lossy(&bytes)).flatten();
    let asks = parsed
        .and_then(|raw| parse(&asks_schema(), Some(&raw)))
        .flatten()
        .filter(|asks| {
            asks.as_array().is_some_and(|a| {
                a.iter()
                    .all(|c| c["turns"].as_array().is_some_and(|t| !t.is_empty()))
            })
        });
    match asks {
        Some(Value::Array(asks)) => asks,
        _ => {
            let _ = std::fs::remove_file(file);
            Vec::new()
        }
    }
}
