//! What a headless agent printed, read as core reads it (agents/claude/result.ts
//! `readClaudeResult`, agents/codex/result.ts `readCodexResult`, agents/antigravity/result.ts
//! `readAntigravityResult`), and a skill run's result from its files (sessions/run/files.ts
//! `runResult`, `compactRunOutput`), with the last lines of a session's output log
//! (sessions/window/output-log.ts `outputTail`).

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::js_json::{entries, num, string, units};

/// `AgentResult`: read, with the fields in core's order, or why not.
pub type Said = Result<Map<String, Value>, String>;

/// `JSON.parse`, or none where it throws: every value JS reads (js_json::parse_js).
fn parse(text: &str) -> Option<Value> {
    crate::js_json::parse_js(text)
}

/// `z.number().nonnegative()`: finite, -0 too.
fn nonneg(v: &Value) -> Option<f64> {
    num(v).filter(|n| n.is_finite() && *n >= 0.0)
}

/// `z.string()`.
fn is_text(v: &Value) -> bool {
    units(v).is_some()
}

/// A JS string of `parts` joined.
fn joined(parts: &[&[u16]]) -> Value {
    string(&parts.concat())
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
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
            .find(|v| entries(v).is_some() && v["type"] == "result")
    });
    let Some(raw) = raw else {
        return Err("claude printed something other than its JSON result".into());
    };
    let not = || "claude printed JSON that is not a result".to_owned();
    let obj = entries(&raw).ok_or_else(not)?;
    let field = |k: &str| obj.get(k);
    let subtype = field("subtype").and_then(units).ok_or_else(not)?;
    let is_error = field("is_error").and_then(Value::as_bool).ok_or_else(not)?;
    let result = match field("result") {
        None => None,
        Some(v) => Some(units(v).ok_or_else(not)?),
    };
    let session = field("session_id").filter(|v| is_text(v)).ok_or_else(not)?;
    if let Some(cost) = field("total_cost_usd") {
        nonneg(cost).ok_or_else(not)?;
    }
    let duration = field("duration_ms")
        .filter(|v| nonneg(v).is_some())
        .ok_or_else(not)?;
    if field("type") != Some(&json!("result")) {
        return Err(not());
    }
    let ok = subtype == utf16("success") && !is_error;
    let mut r = Map::new();
    r.insert("ok".into(), json!(ok));
    r.insert(
        "output".into(),
        string(result.as_deref().unwrap_or_default()),
    );
    r.insert("agentSessionId".into(), session.clone());
    if let Some(cost) = field("total_cost_usd") {
        r.insert("costUsd".into(), cost.clone());
    }
    r.insert("durationMs".into(), duration.clone());
    if !ok {
        let reason = match result.filter(|r| !r.is_empty()) {
            Some(result) if is_error => string(&result),
            _ if is_error => joined(&[&utf16("claude reported an error ("), &subtype, &utf16(")")]),
            _ => joined(&[
                &utf16("claude stopped before it finished ("),
                &subtype,
                &utf16(")"),
            ]),
        };
        r.insert("reason".into(), reason);
    }
    Ok(r)
}

/// `readCodexResult`: codex exec's JSONL, only a completed turn a success.
pub fn codex(stdout: &str) -> Said {
    let invalid = || "codex printed an invalid exec stream".to_owned();
    let (mut session, mut output, mut answered) = (Vec::new(), Vec::new(), false);
    let (mut usage, mut reason, mut completed) = (None::<Value>, None::<Value>, false);
    // `z.object({ type: z.string() }).passthrough()`.
    let event = |v: &Value| entries(v).is_some_and(|o| o.get("type").is_some_and(is_text));
    let text = |v: &Value| units(v).ok_or_else(invalid);
    for line in stdout
        .split('\n')
        .filter(|l| !crate::schema::js_trim(l).is_empty())
    {
        let e = parse(line).filter(event).ok_or_else(invalid)?;
        let e = entries(&e).ok_or_else(invalid)?;
        let at = |k: &str| e.get(k).unwrap_or(&Value::Null);
        match e["type"].as_str() {
            Some("thread.started") => session = text(at("thread_id"))?,
            Some("item.completed") => {
                let item = Some(at("item")).filter(|v| event(v)).ok_or_else(invalid)?;
                let item = entries(item).ok_or_else(invalid)?;
                if item["type"] == "agent_message" {
                    output = text(item.get("text").unwrap_or(&Value::Null))?;
                    answered = true;
                }
            }
            Some("turn.completed") => {
                let u = entries(at("usage")).ok_or_else(invalid)?;
                if !u.values().all(|v| nonneg(v).is_some()) {
                    return Err(invalid());
                }
                usage = Some(Value::Object(u.clone()));
                completed = true;
            }
            Some("error") => reason = Some(string(&text(at("message"))?)),
            Some("turn.failed") => {
                let error = entries(at("error")).ok_or_else(invalid)?;
                let message = error.get("message").and_then(units);
                reason = Some(string(&message.ok_or_else(invalid)?));
            }
            _ => {}
        }
    }
    // `!reason`: an empty one is none, though `??=` keeps it.
    let said = |r: &Option<Value>| r.as_ref().and_then(units).is_some_and(|u| !u.is_empty());
    if session.is_empty() && !said(&reason) {
        return Err("codex printed no thread result".into());
    }
    if !completed {
        reason.get_or_insert_with(|| json!("codex stopped before its turn completed"));
    } else if !answered {
        reason.get_or_insert_with(|| json!("codex printed no agent message"));
    }
    let reason = Some(reason).filter(said).flatten();
    let mut r = Map::new();
    r.insert("ok".into(), json!(reason.is_none()));
    r.insert("output".into(), string(&output));
    r.insert("agentSessionId".into(), string(&session));
    if let Some(usage) = usage {
        r.insert("usage".into(), usage);
    }
    if let Some(reason) = reason {
        r.insert("reason".into(), reason);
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
    let o = entries(&v).ok_or_else(invalid)?;
    let id = o
        .get("conversation_id")
        .and_then(units)
        .and_then(|u| String::from_utf16(&u).ok())
        .filter(|s| uuid(s));
    let status = o.get("status").and_then(units);
    let response = o.get("response").and_then(units);
    let error = match o.get("error") {
        None => None,
        Some(e) => Some(units(e).ok_or_else(invalid)?),
    };
    let seconds = o.get("duration_seconds").and_then(nonneg);
    let usage = match o.get("usage") {
        None => None,
        Some(u) => match entries(u) {
            Some(m) if m.values().all(|v| nonneg(v).is_some()) => Some(Value::Object(m.clone())),
            _ => return Err(invalid()),
        },
    };
    let (Some(id), Some(status), Some(response), Some(seconds)) = (id, status, response, seconds)
    else {
        return Err(invalid());
    };
    let success = status == utf16("SUCCESS");
    let trimmed = crate::schema::js_trim(&String::from_utf16_lossy(&response)).to_owned();
    let ok = success && !trimmed.is_empty();
    let mut r = Map::new();
    r.insert("ok".into(), json!(ok));
    r.insert("output".into(), string(&response));
    r.insert("agentSessionId".into(), json!(id));
    // Math.round: half up; a whole number (past 2^52 every one is) as it is.
    let ms = seconds * 1000.0;
    let ms = if ms.fract() == 0.0 {
        ms
    } else {
        (ms + 0.5).floor()
    };
    r.insert("durationMs".into(), ::js_json::number(ms));
    if let Some(usage) = usage {
        r.insert("usage".into(), usage);
    }
    if !ok {
        let reason = match error {
            Some(e) => string(&e),
            None if success => json!("agy returned no response; check its stderr for denied tools"),
            None => joined(&[&utf16("agy ended with "), &status]),
        };
        r.insert("reason".into(), reason);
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
mod twin {
    /// The fuzz twin against core's readers: `RESULT_TWIN=<cases.jsonl>`, each
    /// `[agent, stdout, JSON.stringify(result less read) or null, reason or null]`.
    #[test]
    #[ignore]
    fn twin_against_core() {
        let path = std::env::var("RESULT_TWIN").unwrap();
        let (mut ok, mut bad) = (0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (agent, stdout, read, reason): (String, String, Option<String>, Option<String>) =
                serde_json::from_str(line).unwrap();
            let got = super::read(&agent, &stdout);
            let same = match &got {
                Ok(map) => {
                    Some(crate::js_json::compact(&serde_json::Value::Object(
                        map.clone(),
                    ))) == read
                }
                Err(why) => Some(why) == reason.as_ref(),
            };
            if same {
                ok += 1;
            } else {
                bad.push(format!(
                    "{agent} {stdout:?}: rust {got:?} node {read:?} {reason:?}"
                ));
            }
        }
        eprintln!("{}", serde_json::json!({"ok": ok, "bad": bad.len()}));
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(12)]);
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
