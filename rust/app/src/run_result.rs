//! What a headless agent printed, read as core reads it (agents/claude/result.ts
//! `readClaudeResult`, agents/codex/result.ts `readCodexResult`, agents/antigravity/result.ts
//! `readAntigravityResult`), and a skill run's result from its files (sessions/run/files.ts
//! `runResult`, `compactRunOutput`), with the last lines of a session's output log
//! (sessions/window/output-log.ts `outputTail`).

use std::path::Path;

use serde_json::{Map, Value, json};

/// `AgentResult`: read, with the fields in core's order, or why not.
pub type Said = Result<Map<String, Value>, String>;

/// `JSON.parse`, or none where it throws. shortcut: a text serde_json and JSON.parse read apart
/// (a lone surrogate escape) reads as not JSON; port js_json's doubt here if an agent prints one.
fn parse(text: &str) -> Option<Value> {
    crate::js_json::parse(text).flatten()
}

fn nonneg(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| *n >= 0.0)
}

/// `readClaudeResult`: one result object, or a stream's last result line.
pub fn claude(stdout: &str) -> Said {
    let text = crate::schema::js_trim(stdout);
    if text.is_empty() {
        return Err("claude printed no result".into());
    }
    let raw = parse(text).or_else(|| {
        text.split('\n')
            .rev()
            .filter_map(parse)
            .find(|v| v.is_object() && v["type"] == "result")
    });
    let Some(raw) = raw else {
        return Err("claude printed something other than its JSON result".into());
    };
    let not = || "claude printed JSON that is not a result".to_owned();
    let obj = raw.as_object().ok_or_else(not)?;
    let subtype = obj.get("subtype").and_then(Value::as_str).ok_or_else(not)?;
    let is_error = obj
        .get("is_error")
        .and_then(Value::as_bool)
        .ok_or_else(not)?;
    let result = match obj.get("result") {
        None => None,
        Some(Value::String(s)) => Some(s.as_str()),
        Some(_) => return Err(not()),
    };
    let session = obj
        .get("session_id")
        .and_then(Value::as_str)
        .ok_or_else(not)?;
    let cost = match obj.get("total_cost_usd") {
        None => None,
        Some(v) => Some(nonneg(v).ok_or_else(not)?),
    };
    let duration = obj.get("duration_ms").and_then(nonneg).ok_or_else(not)?;
    if obj.get("type") != Some(&json!("result")) {
        return Err(not());
    }
    let ok = subtype == "success" && !is_error;
    let mut r = Map::new();
    r.insert("ok".into(), json!(ok));
    r.insert("output".into(), json!(result.unwrap_or_default()));
    r.insert("agentSessionId".into(), json!(session));
    if let Some(cost) = cost {
        r.insert("costUsd".into(), obj["total_cost_usd"].clone());
        let _ = cost;
    }
    r.insert("durationMs".into(), obj["duration_ms"].clone());
    let _ = duration;
    if !ok {
        let reason = if is_error {
            result
                .filter(|r| !r.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("claude reported an error ({subtype})"))
        } else {
            format!("claude stopped before it finished ({subtype})")
        };
        r.insert("reason".into(), json!(reason));
    }
    Ok(r)
}

/// `readCodexResult`: codex exec's JSONL, only a completed turn a success.
pub fn codex(stdout: &str) -> Said {
    let invalid = || "codex printed an invalid exec stream".to_owned();
    let (mut session, mut output, mut answered) = (String::new(), String::new(), false);
    let (mut usage, mut reason, mut completed) = (None::<Value>, None::<String>, false);
    let event = |v: &Value| v.is_object() && v["type"].is_string();
    for line in stdout
        .split('\n')
        .filter(|l| !crate::schema::js_trim(l).is_empty())
    {
        let e = parse(line).filter(event).ok_or_else(invalid)?;
        match e["type"].as_str() {
            Some("thread.started") => session = e["thread_id"].as_str().ok_or_else(invalid)?.into(),
            Some("item.completed") => {
                let item = Some(e["item"].clone()).filter(event).ok_or_else(invalid)?;
                if item["type"] == "agent_message" {
                    output = item["text"].as_str().ok_or_else(invalid)?.into();
                    answered = true;
                }
            }
            Some("turn.completed") => {
                let u = e["usage"].as_object().ok_or_else(invalid)?;
                if !u.values().all(|v| nonneg(v).is_some()) {
                    return Err(invalid());
                }
                usage = Some(e["usage"].clone());
                completed = true;
            }
            Some("error") => reason = Some(e["message"].as_str().ok_or_else(invalid)?.into()),
            Some("turn.failed") => {
                let error = e["error"].as_object().ok_or_else(invalid)?;
                let message = error.get("message").and_then(Value::as_str);
                reason = Some(message.ok_or_else(invalid)?.into());
            }
            _ => {}
        }
    }
    if session.is_empty() && reason.is_none() {
        return Err("codex printed no thread result".into());
    }
    if !completed {
        reason.get_or_insert_with(|| "codex stopped before its turn completed".into());
    } else if !answered {
        reason.get_or_insert_with(|| "codex printed no agent message".into());
    }
    let mut r = Map::new();
    r.insert("ok".into(), json!(reason.is_none()));
    r.insert("output".into(), json!(output));
    r.insert("agentSessionId".into(), json!(session));
    if let Some(usage) = usage {
        r.insert("usage".into(), usage);
    }
    if let Some(reason) = reason {
        r.insert("reason".into(), json!(reason));
    }
    Ok(r)
}

/// zod's `z.uuid()`: an RFC 9562 UUID, or the nil or max one.
fn uuid(s: &str) -> bool {
    let b = s.as_bytes();
    let hex = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_hexdigit);
    let shaped = b.len() == 36
        && [8, 13, 18, 23].iter().all(|i| b[*i] == b'-')
        && hex(0..8)
        && hex(9..13)
        && hex(14..18)
        && hex(19..23)
        && hex(24..36);
    shaped
        && ((b'1'..=b'8').contains(&b[14]) && b"89abAB".contains(&b[19])
            || s == "00000000-0000-0000-0000-000000000000"
            || s.eq_ignore_ascii_case("ffffffff-ffff-ffff-ffff-ffffffffffff"))
}

/// `readAntigravityResult`: agy's one JSON result.
pub fn antigravity(stdout: &str) -> Said {
    let invalid = || "agy printed an invalid result".to_owned();
    let v = parse(stdout).ok_or_else(invalid)?;
    let o = v.as_object().ok_or_else(invalid)?;
    let id = o
        .get("conversation_id")
        .and_then(Value::as_str)
        .filter(|s| uuid(s));
    let status = o.get("status").and_then(Value::as_str);
    let response = o.get("response").and_then(Value::as_str);
    let error = match o.get("error") {
        None => None,
        Some(Value::String(s)) => Some(s.as_str()),
        Some(_) => return Err(invalid()),
    };
    let seconds = o.get("duration_seconds").and_then(nonneg);
    let usage = match o.get("usage") {
        None => None,
        Some(u)
            if u.as_object()
                .is_some_and(|m| m.values().all(|v| nonneg(v).is_some())) =>
        {
            Some(u.clone())
        }
        Some(_) => return Err(invalid()),
    };
    let (Some(id), Some(status), Some(response), Some(seconds)) = (id, status, response, seconds)
    else {
        return Err(invalid());
    };
    let ok = status == "SUCCESS" && !crate::schema::js_trim(response).is_empty();
    let mut r = Map::new();
    r.insert("ok".into(), json!(ok));
    r.insert("output".into(), json!(response));
    r.insert("agentSessionId".into(), json!(id));
    // Math.round: half up.
    r.insert(
        "durationMs".into(),
        json!((seconds * 1000.0 + 0.5).floor() as i64),
    );
    if let Some(usage) = usage {
        r.insert("usage".into(), usage);
    }
    if !ok {
        let reason = error.map(str::to_owned).unwrap_or_else(|| {
            if status == "SUCCESS" {
                "agy returned no response; check its stderr for denied tools".into()
            } else {
                format!("agy ended with {status}")
            }
        });
        r.insert("reason".into(), json!(reason));
    }
    Ok(r)
}

/// `AGENTS[agent].headless.result`.
pub fn read(agent: &str, stdout: &str) -> Said {
    match agent {
        "codex" => codex(stdout),
        "antigravity" => antigravity(stdout),
        _ => claude(stdout),
    }
}

/// `runOutput`: `<runs>/<id>.json`.
pub fn output_file(runs: &str, id: &str) -> String {
    format!("{runs}/{id}.json")
}

/// `runInput`: `<runs>/<id>.input`.
pub fn input_file(runs: &str, id: &str) -> String {
    format!("{runs}/{id}.input")
}

/// output-log.ts MAX_BYTES and KEEP_BYTES: a log past the first is cut to the last.
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const KEEP_BYTES: u64 = 5 * 1024 * 1024;

/// `outputTail`: the last `lines` plain lines of session `id`'s output log, every one without
/// `lines`; none when it has no log. A log past 20 MB is cut first, under its lock.
/// shortcut: reads the whole log (20 MB at most) where core reads its end in doubling chunks; a
/// sequence cut by core's chunk edge reads whole here. Read the end only if a run's log grows.
pub fn output_tail(logs: &str, id: &str, lines: Option<usize>) -> Option<Vec<String>> {
    let file = format!("{logs}/{id}.log");
    let size = std::fs::metadata(&file).ok()?.len();
    if size > MAX_BYTES {
        let lock = std::path::PathBuf::from(format!("{file}.lock"));
        crate::state::locked_at(&lock, || {
            let bytes = std::fs::read(&file).ok()?;
            if (bytes.len() as u64) <= MAX_BYTES {
                return Some(());
            }
            let kept = &bytes[bytes.len() - KEEP_BYTES as usize..];
            let from = kept.iter().position(|b| *b == b'\n').map_or(0, |at| at + 1);
            std::fs::write(&file, &kept[from..]).ok()
        });
    }
    let text = String::from_utf8_lossy(&std::fs::read(&file).ok()?).into_owned();
    let mut plain: Vec<String> = crate::terminal_text::plain_text(&text)
        .split('\n')
        .map(|l| l.trim_end_matches(crate::schema::is_js_space))
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    if let Some(n) = lines {
        plain.drain(..plain.len().saturating_sub(n));
    }
    Some(plain)
}

/// How an agent exited: its status, or the signal that killed it (`Exit`).
#[derive(Clone, Default)]
pub struct Exit {
    pub status: Option<i64>,
    pub signal: Option<String>,
}

impl Exit {
    /// `paneExit` of a dead pane row.
    pub fn of_pane(pane: &Value) -> Exit {
        Exit {
            status: pane["deadStatus"].as_i64(),
            signal: pane["deadSignal"].as_str().map(str::to_owned),
        }
    }

    /// The exit a record's `exited` event keeps.
    pub fn of_event(e: &Value) -> Exit {
        Exit {
            status: e["status"].as_i64(),
            signal: e["signal"].as_str().map(str::to_owned),
        }
    }

    /// `exitState`: failed on a signal or a nonzero status.
    fn failed(&self) -> bool {
        self.signal.is_some() || self.status.unwrap_or(0) != 0
    }
}

/// `Date.parse` of a record's ISO time, in ms.
fn ms(iso: &str) -> i64 {
    crate::schema::iso_ms(iso).unwrap_or(0)
}

/// `runResult`: what run `r` printed, not ok when it exited nonzero or by a signal; output that
/// does not read is not ok, with why, how it exited, and the last line its pane showed.
pub fn run_result(
    runs: &str,
    logs: &str,
    r: &Map<String, Value>,
    exit: Option<&Exit>,
    at: &str,
) -> Map<String, Value> {
    let text = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default();
    let (id, agent) = (text("id"), text("agent"));
    let file = output_file(runs, id);
    let said = match std::fs::read(&file) {
        Ok(bytes) => read(agent, &String::from_utf8_lossy(&bytes)),
        Err(_) => Err(format!("no output at {file}")),
    };
    let took = (ms(at) - ms(text("startedAt"))).max(0);
    let failed = exit.is_some_and(Exit::failed);
    let how = match exit {
        None => format!("its window closed before {agent} finished"),
        Some(Exit {
            signal: Some(s), ..
        }) => format!("{agent} was killed by {s}"),
        Some(e) => format!("{agent} exited with status {}", e.status.unwrap_or(0)),
    };
    match said {
        Ok(mut read) => {
            if !read.contains_key("durationMs") {
                read.insert("durationMs".into(), json!(took));
            }
            if read["ok"] == true && failed {
                read.insert("ok".into(), json!(false));
                read.insert("reason".into(), json!(how));
            }
            read
        }
        Err(reason) => {
            let last = output_tail(logs, id, Some(1)).and_then(|l| l.into_iter().next());
            let parts: Vec<String> = [
                Some(reason),
                (failed || exit.is_none()).then_some(how),
                last,
            ]
            .into_iter()
            .flatten()
            .filter(|p| !p.is_empty())
            .collect();
            let mut out = Map::new();
            out.insert("ok".into(), json!(false));
            out.insert("output".into(), json!(""));
            out.insert("agentSessionId".into(), json!(text("agentSessionId")));
            out.insert("durationMs".into(), json!(took));
            out.insert("reason".into(), json!(parts.join("; ")));
            out
        }
    }
}

/// `compactRunOutput`: a streamed output cut to its last result line once the run has ended.
pub fn compact(runs: &str, id: &str) {
    let file = output_file(runs, id);
    let Ok(bytes) = std::fs::read(&file) else {
        return;
    };
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = crate::schema::js_trim(&text).split('\n').collect();
    if lines.len() < 2 {
        return;
    }
    let result = lines
        .iter()
        .rev()
        .find(|l| parse(l).is_some_and(|v| v.is_object() && v["type"] == "result"));
    if let Some(line) = result {
        crate::state::write_atomic(Path::new(&file), format!("{line}\n").as_bytes(), 0o600);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_results_read_as_core_reads_them() {
        let ok = claude(r#"{"type":"result","subtype":"success","is_error":false,"result":"hi","session_id":"s","total_cost_usd":0.5,"duration_ms":7}"#).unwrap();
        assert_eq!(
            Value::Object(ok).to_string(),
            r#"{"ok":true,"output":"hi","agentSessionId":"s","costUsd":0.5,"durationMs":7}"#
        );
        let stream = "{\"type\":\"system\"}\n{\"type\":\"result\",\"subtype\":\"error_max_turns\",\"is_error\":false,\"session_id\":\"s\",\"duration_ms\":1}";
        assert_eq!(
            claude(stream).unwrap()["reason"],
            "claude stopped before it finished (error_max_turns)"
        );
        assert_eq!(
            claude("x").unwrap_err(),
            "claude printed something other than its JSON result"
        );
        assert_eq!(
            claude("5").unwrap_err(),
            "claude printed JSON that is not a result"
        );
    }

    #[test]
    fn codex_and_agy_results_read_as_core_reads_them() {
        let c = codex("{\"type\":\"thread.started\",\"thread_id\":\"t\"}\n").unwrap();
        assert_eq!(c["reason"], "codex stopped before its turn completed");
        assert_eq!(
            codex("[]").unwrap_err(),
            "codex printed an invalid exec stream"
        );
        let a = antigravity(r#"{"conversation_id":"44444444-2222-4333-8444-555555555555","status":"SUCCESS","response":" ","duration_seconds":1.2345}"#).unwrap();
        assert_eq!(a["durationMs"], 1235);
        assert_eq!(
            a["reason"],
            "agy returned no response; check its stderr for denied tools"
        );
    }
}
