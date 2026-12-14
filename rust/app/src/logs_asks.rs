//! Ask's kept conversations and streamed answers (logs/ask-history.ts `readAsks`, ask-stream.ts
//! `streamedAnswer`): `logs asks` and `logs asking`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::gcp_config::view_fields;
use crate::output::{fail_with, say_data};
use crate::schema::*;

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs asks" => {
            let asks = read_asks(Path::new(&crate::profile::path_of(call, "cloudAsks")))?;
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
        "logs asking" => {
            let token = call.arg("token");
            if let Some(refused) = token_refusal(call, token) {
                return Some(refused);
            }
            let runs = crate::profile::path_of(call, "runs");
            let file = Path::new(&runs).join(format!("{token}.ask"));
            let session = match std::fs::read(&file) {
                Ok(bytes) => crate::schema::js_trim(&String::from_utf8(bytes).ok()?).to_owned(),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(_) => return None,
            };
            let live = if session.is_empty() {
                json!({"session": null, "text": ""})
            } else {
                let out = Path::new(&runs).join(format!("{session}.json"));
                let text = match std::fs::read(&out) {
                    Ok(bytes) => claude_stream(&String::from_utf8(bytes).ok()?)?,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                    Err(_) => return None,
                };
                json!({"session": session, "text": text})
            };
            let text = live["text"].as_str()?;
            let text = if text.is_empty() {
                "no answer yet"
            } else {
                text
            }
            .to_owned();
            Some(say_data(call.json, &live, &text))
        }
        _ => None,
    }
}

/// `parseWith(STREAM_TOKEN, token, '--stream')`'s refusal of a token that is no stream token.
pub fn token_refusal(call: &Call, token: &str) -> Option<ExitCode> {
    if stream_token(token) {
        return None;
    }
    let message = "a token of 8 to 64 letters, digits, _ or -";
    let details = json!({"issues": [{"path": "", "message": message}]});
    let full = format!("--stream: (root): {message}");
    Some(fail_with(call.json, "invalid_config", &full, Some(details)))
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
pub fn claude_stream(stdout: &str) -> Option<String> {
    let mut text = String::new();
    for line in stdout.split('\n') {
        let Some(d) = crate::js_json::parse(line)? else {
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
    Some(text)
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
        ("model", opt(text())),
        ("durationMs", opt(any())),
        ("costUsd", opt(any())),
        ("entries", opt(list(entry))),
    ]);
    list(Strip(vec![("id", text()), ("turns", list(turn))]))
}

/// ask-history.ts `readAsks` (`readCache`): the kept conversations, newest first; none when the
/// file is missing, and none when it does not read, which removes it.
pub fn read_asks(file: &Path) -> Option<Vec<Value>> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    // readFileSync(file, 'utf8'): bytes that are not UTF-8 read as U+FFFD.
    let parsed = crate::js_json::parse_strings(&String::from_utf8_lossy(&bytes))?;
    if parsed.as_ref().is_some_and(|v| !crate::js_json::ordered(v)) {
        return None;
    }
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
        Some(Value::Array(asks)) => Some(asks),
        _ => {
            let _ = std::fs::remove_file(file);
            Some(Vec::new())
        }
    }
}
