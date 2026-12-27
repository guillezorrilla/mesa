//! What each agent's transcripts say it charged: agents/claude/usage.ts
//! (`claudeUsageFiles`, `claudeReading`, `claudeUsage`) and agents/codex/usage.ts (`codexUsage`), with
//! each agent's transcript lookup (claude `transcriptFile`, codex `rolloutForThread`). `None` is
//! unsure: a line serde_json refuses where JSON.parse may not, a time V8 may read another way.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::sessions::native::history::{codex_home, env_dir, parsed, rollout_files};
use crate::usage::ledger::Row;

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
        "antigravity" => Some(crate::agents::antigravity::lines::transcript(&home, id)),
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

/// readline's lines of a file (crlfDelay Infinity): split at \n, \r\n and \r.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n')
        .flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'))
}

/// usage/records.ts `count`: a safe, non-negative integer, else null.
fn count(v: Option<&Value>) -> Option<f64> {
    let n = v?.as_f64()?;
    (n >= 0.0 && n.fract() == 0.0 && n <= 9_007_199_254_740_991.0).then_some(n)
}

fn num(n: Option<f64>) -> Value {
    n.map_or(Value::Null, crate::shared::formats::js_json::number)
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

/// The readings in `files` and whether every reply was readable: `Ok(None)` when unsure, `Err` when a file does not read.
pub fn read(
    agent: &str,
    files: &[PathBuf],
    session: &str,
    native: &str,
) -> std::io::Result<Option<(Vec<Row>, bool)>> {
    let mut complete = true;
    let mut rows = Vec::new();
    let mut at = HashMap::new();
    // One file at a time: a session's transcripts can be gigabytes together.
    for file in files {
        let text = String::from_utf8(fs::read(file)?)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
        let sure = match agent {
            "claude" => claude(lines(&text), session, native, &mut rows, &mut at),
            "antigravity" => {
                complete &= antigravity(lines(&text), session, native, &mut rows);
                Some(())
            }
            _ => codex(lines(&text), session, native, &mut rows),
        };
        if sure.is_none() {
            return Ok(None);
        }
    }
    Ok(Some((rows, complete)))
}

/// Antigravity records uncached input and cache reads separately, one reading per reply.
fn antigravity<'a>(
    lines: impl Iterator<Item = &'a str>,
    session: &str,
    native: &str,
    rows: &mut Vec<Row>,
) -> bool {
    use crate::agents::antigravity::lines::model_and_effort;
    use crate::usage::ledger::Tokens;
    let mut complete = true;
    for line in lines {
        if !line.contains("PLANNER_RESPONSE") {
            continue;
        }
        let Some(Some(entry)) = parsed(line) else {
            complete = false;
            continue;
        };
        let text = |key: &str| entry.get(key).and_then(Value::as_str);
        if text("source") != Some("MODEL") || text("type") != Some("PLANNER_RESPONSE") {
            continue;
        }
        let step = entry.get("step_index").and_then(Value::as_u64);
        let at = text("created_at").and_then(crate::shared::formats::schema::iso_offset_ms);
        let (Some(step), Some(at)) = (step, at) else {
            complete = false;
            continue;
        };
        let tokens = |key: &str| count(entry.get(key)).map(|n| n as u64);
        // A partial rewrite must not replace a good reading already in the ledger.
        let (Some(input), Some(output), Some(cached)) = (
            tokens("input_tokens"),
            tokens("output_tokens"),
            tokens("cache_read_tokens"),
        ) else {
            complete = false;
            continue;
        };
        rows.push(Row {
            id: format!("antigravity:{native}:{step}"),
            session: session.into(),
            agent: "antigravity".into(),
            native_session_id: native.into(),
            model: text("model").map(|id| model_and_effort(id).0.to_owned()),
            at: crate::shared::state::iso(at),
            source: "antigravity-transcript".into(),
            tier: None,
            tokens: Tokens {
                input: Some(input),
                output: Some(output),
                cache_read: Some(cached),
                cache_write: Some(0),
                ..Tokens::default()
            },
            price_version: None,
            estimated_cost_usd: None,
            org: None,
            person: None,
        });
    }
    complete
}

/// `claudeUsage`: each line's reading (`claudeReading`) added to `rows`, a repeated message id
/// updating its first, whose place `at` keeps.
fn claude<'a>(
    lines: impl Iterator<Item = &'a str>,
    session: &str,
    native: &str,
    rows: &mut Vec<Row>,
    at: &mut HashMap<String, usize>,
) -> Option<()> {
    for line in lines {
        let Some(reading) = claude_reading(line, session, native)? else {
            continue;
        };
        let row: Row = serde_json::from_value(reading).ok()?;
        match at.entry(row.id.clone()) {
            Entry::Occupied(slot) => rows[*slot.get()] = row,
            Entry::Vacant(slot) => {
                slot.insert(rows.len());
                rows.push(row);
            }
        }
    }
    Some(())
}

/// `claudeReading` through `usageLine`.
pub(crate) fn claude_reading(line: &str, session: &str, native: &str) -> Option<Option<Value>> {
    if !line.contains("compact_boundary")
        && !(line.contains("\"assistant\"") && line.contains("\"usage\""))
    {
        return Some(None);
    }
    // serde_json is several times faster; what it refuses (a broken character) `parsed` reads.
    let entry = match serde_json::from_str(line) {
        Ok(entry) => entry,
        Err(_) => match parsed(line)? {
            Some(entry) => entry,
            None => return Some(None),
        },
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
    if !crate::shared::formats::schema::iso_datetime(timestamp) {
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
        // Claude Code's own messages (no model) say null.
        let Some(v) = usage.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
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
fn codex<'a>(
    lines: impl Iterator<Item = &'a str>,
    session: &str,
    native: &str,
    rows: &mut Vec<Row>,
) -> Option<()> {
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
        if !crate::shared::formats::schema::iso_datetime(timestamp) {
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
        rows.push(serde_json::from_value(Value::Object(row)).ok()?);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_character_hides_no_reading_and_a_repeated_message_counts_once() {
        let line = |id: &str, output: u64, text: &str| {
            format!(
                r#"{{"type":"assistant","timestamp":"2026-01-01T00:00:00Z","message":{{"id":"{id}","content":"{text}","usage":{{"input_tokens":1,"output_tokens":{output}}}}}}}"#
            )
        };
        let text = [
            line("a", 1, r"half \ud83d"),
            line("b", 2, ""),
            line("a", 3, ""),
        ]
        .join("\r\n");
        let (mut rows, mut at) = (Vec::new(), HashMap::new());
        claude(lines(&text), "s", "n", &mut rows, &mut at).unwrap();
        let read: Vec<_> = rows
            .iter()
            .map(|r| (r.id.as_str(), r.tokens.output))
            .collect();
        assert_eq!(read, [("claude:n:a", Some(3)), ("claude:n:b", Some(2))]);
    }

    #[test]
    fn codex_charges_what_its_totals_grew() {
        let line = |at: &str, input: u64, cached: u64, output: u64| {
            json!({"type": "event_msg", "timestamp": at, "payload": {"type": "token_count",
                "info": {"total_token_usage": {"input_tokens": input, "cached_input_tokens": cached,
                "output_tokens": output, "cache_write_input_tokens": 0}}}})
            .to_string()
        };
        let lines = [
            line("2026-01-01T00:00:00Z", 100, 10, 5),
            line("2026-01-01T00:00:01Z", 100, 10, 5),
            line("2026-01-01T00:00:02Z", 50, 0, 1),
            line("2026-01-01T00:00:03Z", 300, 30, 9),
        ];
        let mut rows = Vec::new();
        codex(lines.iter().map(String::as_str), "s", "n", &mut rows).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].tokens.input, Some(180));
        assert_eq!(rows[1].id, "codex:n:2");
    }
}
