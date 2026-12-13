//! Ask's kept conversations and streamed answers (logs/ask-history.ts `readAsks`, ask-stream.ts
//! `streamedAnswer`): `logs asks` and `logs asking`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail_with, say_data};
use crate::schema::*;

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs asks" => {
            let asks = read_asks(Path::new(&crate::profile::path(call, "cloudAsks")?))?;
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
            let token = call.one("token")?;
            if !stream_token(token) {
                let message = "a token of 8 to 64 letters, digits, _ or -";
                let details = json!({"issues": [{"path": "", "message": message}]});
                let full = format!("--stream: (root): {message}");
                return Some(fail_with(call.json, "invalid_config", &full, Some(details)));
            }
            let runs = crate::profile::path(call, "runs")?;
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

/// gcp-config.ts `ENV_NAME`: `/^[A-Za-z0-9][\w-]*$/`.
pub fn env_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.first().is_some_and(u8::is_ascii_alphanumeric)
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// gcp-config.ts `GCP_PROJECT`: `/^[A-Za-z0-9][\w.:-]{0,127}$/`.
pub fn gcp_project(id: &str) -> bool {
    let b = id.as_bytes();
    b.first().is_some_and(u8::is_ascii_alphanumeric)
        && b.len() <= 128
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"_.:-".contains(&c))
}

/// gcp-config.ts `filterProblem`: why `filter` is not one Logging expression; `None` when it is.
pub fn filter_problem(filter: &str) -> Option<&'static str> {
    let (mut depth, mut quote) = (0i64, false);
    let units: Vec<u16> = filter.encode_utf16().collect();
    let mut i = 0;
    while i < units.len() {
        let c = units[i];
        if quote {
            if c == u16::from(b'\\') {
                i += 1;
            } else if c == u16::from(b'"') {
                quote = false;
            }
        } else if c == u16::from(b'"') {
            quote = true;
        } else if c == u16::from(b'(') {
            depth += 1;
        } else if c == u16::from(b')') {
            depth -= 1;
            if depth < 0 {
                return Some("closes a parenthesis it did not open");
            }
        }
        i += 1;
    }
    if quote {
        Some("leaves a quote open")
    } else if depth != 0 {
        Some("leaves a parenthesis open")
    } else {
        None
    }
}

/// gcp-config.ts `CLOUD_SEVERITIES`.
pub const CLOUD_SEVERITIES: &[&str] = &[
    "default",
    "debug",
    "info",
    "notice",
    "warning",
    "error",
    "critical",
    "alert",
    "emergency",
];

/// gcp-config.ts `CloudServiceRef`: `/^[^/\s]+\/[^/\s].*$/` (`.` stops at a line end).
pub fn service_ref(s: &str) -> bool {
    let space = |c: char| crate::schema::is_js_space(c) || c == '/';
    let Some((head, tail)) = s.split_once('/') else {
        return false;
    };
    !head.is_empty()
        && !head.chars().any(space)
        && tail.chars().next().is_some_and(|c| !space(c))
        && !tail
            .chars()
            .any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
}

/// gcp-config.ts `LoggingFilter`: trimmed, not empty, one expression.
pub fn logging_filter() -> S {
    TrimMatches(|f| !f.is_empty() && filter_problem(f).is_none())
}

/// gcp-config.ts `CloudViewSchema`'s fields, `name` first.
pub fn view_fields(name: bool) -> Vec<(&'static str, S)> {
    let mut fields = Vec::new();
    if name {
        fields.push((
            "name",
            Text {
                trim: true,
                min: 1,
                max: 60,
            },
        ));
    }
    fields.extend([
        ("env", opt(Matches(env_name))),
        ("services", opt(list(Matches(service_ref)))),
        ("severity", opt(Enum(CLOUD_SEVERITIES))),
        (
            "text",
            opt(Text {
                trim: false,
                min: 1,
                max: usize::MAX,
            }),
        ),
        ("fields", opt(record(text()))),
        ("filter", opt(logging_filter())),
        ("projects", opt(list(Matches(gcp_project)))),
        (
            "metric",
            opt(Text {
                trim: false,
                min: 1,
                max: usize::MAX,
            }),
        ),
    ]);
    fields
}

/// ask-history.ts `AsksSchema` (turns checked non-empty by `read_asks`).
fn asks_schema() -> S {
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
    let query = Loose(vec![
        ("project", opt(text())),
        ("filter", text()),
        ("own", opt(own())),
    ]);
    let entry = Loose(vec![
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
    let turn = Loose(vec![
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
    list(Loose(vec![("id", text()), ("turns", list(turn))]))
}

/// ask-history.ts `readAsks` (`readCache`): the kept conversations, newest first; none when the
/// file is missing, and none when it does not read, which removes it.
pub fn read_asks(file: &Path) -> Option<Vec<Value>> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    let parsed = match String::from_utf8(bytes) {
        Ok(text) => crate::js_json::parse(&text)?,
        Err(_) => return None,
    };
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
