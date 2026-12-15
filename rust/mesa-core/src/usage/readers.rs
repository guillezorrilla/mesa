//! What Claude Code's transcripts and Codex's rollouts say they charged: agents/claude/usage.ts
//! (`claudeUsageFiles`, `claudeReading`, `claudeUsage`) and agents/codex/usage.ts (`codexUsage`), with
//! each agent's transcript lookup (claude `transcriptFile`, codex `rolloutForThread`). `None` is
//! unsure: a line serde_json refuses where JSON.parse may not, a time V8 may read another way.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::sessions::native::history::{codex_home, env_dir, parsed, rollout_files};

/// Whether a folder from the environment joins as Node's path.join would leave it: absolute, no
/// empty, `.` or `..` part, no trailing slash.
fn plain(dir: &Path) -> bool {
    let Some(s) = dir.to_str() else { return false };
    s.starts_with('/')
        && s.len() > 1
        && !s.ends_with('/')
        && s[1..]
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..")
}

/// The agent's transcript of conversation `id` (`transcripts.file`): `Some(None)` when there is none.
pub fn transcript(agent: &str, id: &str) -> Option<Option<PathBuf>> {
    if id.contains(['/', '\0']) {
        return None;
    }
    let home = crate::profile::context::home();
    match agent {
        "claude" => {
            let dir = env_dir("CLAUDE_CONFIG_DIR", &home, ".claude").join("projects");
            if !plain(&dir) {
                return None;
            }
            if !dir.exists() {
                return Some(None);
            }
            // readdirSync(transcripts) lists files too, and throws when it is not a folder.
            let mut names: Vec<_> = fs::read_dir(&dir)
                .ok()?
                .map(|e| e.map(|e| e.file_name()))
                .collect::<Result<_, _>>()
                .ok()?;
            names.sort();
            Some(
                names
                    .iter()
                    .map(|folder| dir.join(folder).join(format!("{id}.jsonl")))
                    .find(|f| f.exists()),
            )
        }
        "codex" => {
            let dir = codex_home(&home).join("sessions");
            if !plain(&dir) {
                return None;
            }
            let suffix = format!("-{id}.jsonl");
            Some(
                rollout_files(&dir)?
                    .into_iter()
                    .find(|f| f.to_str().is_some_and(|s| s.ends_with(&suffix))),
            )
        }
        _ => Some(None),
    }
}

/// `usage.files(file)`: Claude's transcript then its subagents' beside it, sorted; Codex's alone.
pub fn files(agent: &str, file: &Path) -> Option<Vec<PathBuf>> {
    let mut out = vec![file.to_path_buf()];
    if agent != "claude" {
        return Some(out);
    }
    let text = file.to_str()?;
    let folder = PathBuf::from(text.strip_suffix(".jsonl").unwrap_or(text)).join("subagents");
    let Ok(entries) = fs::read_dir(&folder) else {
        return Some(out);
    };
    let mut names = Vec::new();
    for entry in entries {
        let name = entry.ok()?.file_name().into_string().ok()?;
        if name.ends_with(".jsonl") {
            names.push(name);
        }
    }
    // Array.prototype.sort: by UTF-16 units.
    names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    out.extend(names.into_iter().map(|n| folder.join(n)));
    Some(out)
}

/// readline's lines of a file (crlfDelay Infinity): split at \n, \r\n and \r, the last kept
/// when it is not empty.
fn lines(file: &Path) -> std::io::Result<Vec<String>> {
    let text = String::from_utf8_lossy(&fs::read(file)?).into_owned();
    let mut out = Vec::new();
    let mut line = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => out.push(std::mem::take(&mut line)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(std::mem::take(&mut line));
            }
            c => line.push(c),
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    Ok(out)
}

/// usage/records.ts `count`: a safe, non-negative integer, else null.
fn count(v: Option<&Value>) -> Option<f64> {
    let n = v?.as_f64()?;
    (n >= 0.0 && n.fract() == 0.0 && n <= 9_007_199_254_740_991.0).then_some(n)
}

fn num(n: Option<f64>) -> Value {
    n.map_or(Value::Null, crate::shared::js_json::number)
}

/// `String(value)` for a scalar; `None` for an object or array.
fn js_string(v: &Value) -> Option<String> {
    Some(match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => cli_help::js::number_to_string(n.as_f64()?),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        _ => return None,
    })
}

/// The readings in `files`: `Ok(None)` when unsure, `Err` when a file does not read.
pub fn read(
    agent: &str,
    files: &[PathBuf],
    session: &str,
    native: &str,
) -> std::io::Result<Option<Vec<Value>>> {
    let mut all = Vec::new();
    for file in files {
        all.extend(lines(file)?);
    }
    Ok(match agent {
        "claude" => claude(&all, session, native),
        _ => codex(&all, session, native),
    })
}

/// `claudeUsage`: each line's reading (`claudeReading`), a repeated message id updating its first.
fn claude(lines: &[String], session: &str, native: &str) -> Option<Vec<Value>> {
    let mut readings: Vec<Value> = Vec::new();
    for line in lines {
        let Some(reading) = claude_reading(line, session, native)? else {
            continue;
        };
        match readings.iter_mut().find(|r| r["id"] == reading["id"]) {
            Some(slot) => *slot = reading,
            None => readings.push(reading),
        }
    }
    Some(readings)
}

/// `claudeReading` through `usageLine`.
pub(crate) fn claude_reading(line: &str, session: &str, native: &str) -> Option<Option<Value>> {
    if !line.contains("compact_boundary")
        && !(line.contains("\"assistant\"") && line.contains("\"usage\""))
    {
        return Some(None);
    }
    let Some(entry) = parsed(line)? else {
        return Some(None);
    };
    let message = entry.get("message").and_then(Value::as_object);
    let usage = match message.and_then(|m| m.get("usage")) {
        None | Some(Value::Null) | Some(Value::Bool(false)) => return Some(None),
        Some(Value::Object(u)) => u,
        // A truthy usage that is no object reads as one with no fields: left to the original.
        Some(Value::String(s)) if s.is_empty() => return Some(None),
        Some(Value::Number(n)) if n.as_f64() == Some(0.0) => return Some(None),
        Some(_) => return None,
    };
    if entry.get("type").and_then(Value::as_str) != Some("assistant") {
        return Some(None);
    }
    let (Some(id), Some(timestamp)) = (
        message.and_then(|m| m.get("id")).and_then(Value::as_str),
        entry.get("timestamp").and_then(Value::as_str),
    ) else {
        return Some(None);
    };
    // Date.parse of anything but the ISO form zod keeps is V8's to judge.
    if !crate::shared::schema::iso_datetime(timestamp) {
        return None;
    }
    let split: Option<Option<&Map<String, Value>>> = match usage.get("cache_creation") {
        Some(Value::Object(o)) => Some(Some(o)),
        Some(Value::Array(_)) => Some(None),
        _ => None,
    };
    let cache_write = count(usage.get("cache_creation_input_tokens"));
    let lifetime = |key: &str| match split {
        Some(fields) => match fields.and_then(|f| f.get(key)) {
            None | Some(Value::Null) => Some(0.0),
            v => count(v),
        },
        None if cache_write == Some(0.0) => Some(0.0),
        None => None,
    };
    let tokens = json!({
        "input": num(count(usage.get("input_tokens"))),
        "output": num(count(usage.get("output_tokens"))),
        "cacheRead": num(count(usage.get("cache_read_input_tokens"))),
        "cacheWrite": num(cache_write),
        "cacheWrite5m": num(lifetime("ephemeral_5m_input_tokens")),
        "cacheWrite1h": num(lifetime("ephemeral_1h_input_tokens")),
    });
    let mut tier = Vec::new();
    for (key, plain_values, prefix) in [
        ("speed", &["standard"][..], ""),
        ("service_tier", &["standard"][..], ""),
        ("inference_geo", &["not_available", "global"][..], "geo-"),
    ] {
        let Some(v) = usage.get(key) else { continue };
        if v.as_str().is_some_and(|s| plain_values.contains(&s)) {
            continue;
        }
        let text = format!("{prefix}{}", js_string(v)?);
        if !text.is_empty() {
            tier.push(text);
        }
    }
    let mut reading = Map::new();
    reading.insert("id".into(), json!(format!("claude:{native}:{id}")));
    reading.insert("session".into(), json!(session));
    reading.insert("agent".into(), json!("claude"));
    reading.insert("nativeSessionId".into(), json!(native));
    if let Some(model) = message
        .and_then(|m| m.get("model"))
        .and_then(Value::as_str)
        .filter(|m| !m.is_empty())
    {
        reading.insert("model".into(), json!(model));
    }
    reading.insert("at".into(), json!(timestamp));
    reading.insert("source".into(), json!("claude-transcript"));
    if !tier.is_empty() {
        reading.insert("tier".into(), json!(tier.join("+")));
    }
    reading.insert("tokens".into(), tokens);
    reading.insert("priceVersion".into(), Value::Null);
    reading.insert("estimatedCostUsd".into(), Value::Null);
    Some(Some(Value::Object(reading)))
}

/// `codexUsage`: a reading per token_count total that grew, the turn's model with it.
fn codex(lines: &[String], session: &str, native: &str) -> Option<Vec<Value>> {
    let mut rows: Vec<Value> = Vec::new();
    let mut previous = [0.0f64; 4];
    let mut model: Option<String> = None;
    for line in lines {
        if !line.contains("\"turn_context\"") && !line.contains("\"token_count\"") {
            continue;
        }
        let Some(entry) = parsed(line)? else {
            continue;
        };
        let payload = entry.get("payload").and_then(Value::as_object);
        if entry.get("type").and_then(Value::as_str) == Some("turn_context") {
            if let Some(m) = payload.and_then(|p| p.get("model")).and_then(Value::as_str) {
                model = Some(m.to_owned());
            }
            continue;
        }
        let usage = payload
            .and_then(|p| p.get("info"))
            .and_then(Value::as_object)
            .and_then(|i| i.get("total_token_usage"));
        let Some(timestamp) = entry.get("timestamp").and_then(Value::as_str) else {
            continue;
        };
        let truthy = !matches!(usage, None | Some(Value::Null) | Some(Value::Bool(false)));
        if entry.get("type").and_then(Value::as_str) != Some("event_msg")
            || payload.and_then(|p| p.get("type")).and_then(Value::as_str) != Some("token_count")
            || !truthy
        {
            continue;
        }
        if !crate::shared::schema::iso_datetime(timestamp) {
            return None;
        }
        let usage = usage.and_then(Value::as_object);
        let field = |k: &str| count(usage.and_then(|u| u.get(k)));
        let (Some(input), Some(output), Some(cache_read), Some(cache_write)) = (
            field("input_tokens"),
            field("output_tokens"),
            field("cached_input_tokens"),
            field("cache_write_input_tokens"),
        ) else {
            continue;
        };
        if cache_read + cache_write > input {
            continue;
        }
        let total = [input, output, cache_read, cache_write];
        if total.iter().zip(previous).any(|(t, p)| *t < p) {
            continue;
        }
        let delta = [
            input - previous[0] - (cache_read - previous[2]) - (cache_write - previous[3]),
            output - previous[1],
            cache_read - previous[2],
            cache_write - previous[3],
        ];
        if delta.iter().any(|d| *d < 0.0) {
            continue;
        }
        previous = total;
        if delta.iter().all(|d| *d == 0.0) {
            continue;
        }
        let mut row = Map::new();
        row.insert(
            "id".into(),
            json!(format!("codex:{native}:{}", rows.len() + 1)),
        );
        row.insert("session".into(), json!(session));
        row.insert("agent".into(), json!("codex"));
        row.insert("nativeSessionId".into(), json!(native));
        if let Some(m) = model.as_deref().filter(|m| !m.is_empty()) {
            row.insert("model".into(), json!(m));
        }
        row.insert("at".into(), json!(timestamp));
        row.insert("source".into(), json!("codex-rollout"));
        row.insert(
            "tokens".into(),
            json!({
                "input": num(Some(delta[0])), "output": num(Some(delta[1])),
                "cacheRead": num(Some(delta[2])), "cacheWrite": num(Some(delta[3])),
                "cacheWrite5m": null, "cacheWrite1h": null,
            }),
        );
        row.insert("priceVersion".into(), Value::Null);
        row.insert("estimatedCostUsd".into(), Value::Null);
        rows.push(Value::Object(row));
    }
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_charges_what_its_totals_grew() {
        let line = |at: &str, input: u64, cached: u64, output: u64| {
            json!({"type": "event_msg", "timestamp": at, "payload": {"type": "token_count",
                "info": {"total_token_usage": {"input_tokens": input, "cached_input_tokens": cached,
                "output_tokens": output, "cache_write_input_tokens": 0}}}})
            .to_string()
        };
        let lines = vec![
            line("2026-01-01T00:00:00Z", 100, 10, 5),
            line("2026-01-01T00:00:01Z", 100, 10, 5),
            line("2026-01-01T00:00:02Z", 50, 0, 1),
            line("2026-01-01T00:00:03Z", 300, 30, 9),
        ];
        let rows = codex(&lines, "s", "n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["tokens"]["input"], 180);
        assert_eq!(rows[1]["id"], "codex:n:2");
    }
}
