//! A skill run's end as tmux's pane-died hook sees it, once the wait in `mesa run` is gone
//! (sessions/run/end.ts `endRun`, files.ts `runResult` and `compactRunOutput`, land.ts
//! `finishRun`, agents/claude/result.ts `readClaudeResult`): its result read from runs/, the
//! session ended done or failed, its window closed, its input removed, its streamed output cut to
//! its result line, and its opening receipt finished (markRunEnded).

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::dispatch::Call;

/// What a run's end needs, settled before the hook writes anything.
pub struct Run {
    /// What claude printed, read (`Ok`), or why it does not read.
    said: Result<Map<String, Value>, String>,
    output: PathBuf,
    input: PathBuf,
    home: String,
    secrets: Vec<String>,
}

/// The run's files read: `None` for the original's ends (another agent's result, a skill whose
/// output lands in the vault, a Vault capture, an output log to quote).
pub fn settle(call: &Call, run: &Value, exit: &Value) -> Option<Run> {
    // shortcut: only claude's result is read here; codex and agy runs go to the original until
    // their readers are ported.
    if run["agent"] != "claude" {
        return None;
    }
    let id = run["id"].as_str()?;
    let runs = PathBuf::from(crate::profile::path(call, "runs")?);
    let output = runs.join(format!("{id}.json"));
    let said = match std::fs::read(&output) {
        Ok(bytes) => read_claude(&String::from_utf8(bytes).ok()?)?,
        Err(_) if !output.exists() => Err(format!("no output at {}", output.to_str()?)),
        Err(_) => return None,
    };
    let ok = said.as_ref().is_ok_and(|r| r["ok"] == true) && !failed(exit);
    // skillOfRun, then finishRun's landings: a note or a capture is the original's to write.
    let goal = run["goal"].as_str().unwrap_or_default();
    let skill = goal
        .strip_prefix(['/', '$'])
        .map(|s| {
            s.split(|c: char| c.is_whitespace())
                .next()
                .unwrap_or_default()
        })
        .filter(|s| !s.is_empty());
    let about = run["about"].as_str().is_some_and(|a| !a.is_empty());
    let project = run["project"].as_str().is_some_and(|p| !p.is_empty());
    let lands = match skill {
        Some("vault-capture") => about,
        Some("session-summary") => ok && about,
        Some("project-brief") => ok && project,
        _ => false,
    };
    // shortcut: outputTail's line from the run's output log is not read here; a run whose result
    // does not read and that has a log goes to the original.
    let log = Path::new(&crate::profile::path(call, "logs")?).join(format!("{id}.log"));
    if lands || (said.is_err() && log.exists()) {
        return None;
    }
    let config = crate::config::load(Path::new(&crate::profile::path(call, "config")?))?;
    Some(Run {
        said,
        output,
        input: runs.join(format!("{id}.input")),
        home: std::env::var("HOME").ok()?,
        secrets: config
            .map(|c| crate::config::secrets(&c))
            .unwrap_or_default(),
    })
}

/// `readClaudeResult`: `Err` with why it does not read; `None` for JSON serde reads otherwise.
fn read_claude(stdout: &str) -> Option<Result<Map<String, Value>, String>> {
    let text = stdout.trim_matches(crate::schema::is_js_space);
    if text.is_empty() {
        return Some(Err("claude printed no result".into()));
    }
    let mut raw: Option<Value> = serde_json::from_str(text).ok();
    if raw.is_none() {
        // A stream's result is its last line.
        raw = text
            .split('\n')
            .rev()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|v| v["type"] == "result");
    }
    let Some(raw) = raw else {
        return Some(Err(
            "claude printed something other than its JSON result".into()
        ));
    };
    let r = raw.as_object();
    let number = |key: &str| r?.get(key).and_then(Value::as_f64).filter(|n| *n >= 0.0);
    let valid = r.is_some_and(|r| {
        r.get("type").is_some_and(|t| t == "result")
            && r.get("subtype").is_some_and(Value::is_string)
            && r.get("is_error").is_some_and(Value::is_boolean)
            && r.get("result").is_none_or(Value::is_string)
            && r.get("session_id").is_some_and(Value::is_string)
            && r.get("total_cost_usd")
                .is_none_or(|c| c.as_f64().is_some_and(|c| c >= 0.0))
    }) && number("duration_ms").is_some();
    if !valid {
        return Some(Err("claude printed JSON that is not a result".into()));
    }
    let r = r?;
    let subtype = r["subtype"].as_str()?;
    let is_error = r["is_error"] == true;
    let ok = subtype == "success" && !is_error;
    let result = r.get("result").and_then(Value::as_str);
    let mut read = Map::new();
    read.insert("ok".into(), json!(ok));
    read.insert("output".into(), json!(result.unwrap_or_default()));
    read.insert("agentSessionId".into(), r["session_id"].clone());
    if let Some(cost) = r.get("total_cost_usd") {
        read.insert("costUsd".into(), cost.clone());
    }
    read.insert("durationMs".into(), r["duration_ms"].clone());
    if !ok {
        let reason = match result.filter(|t| !t.is_empty()) {
            Some(said) if is_error => said.to_owned(),
            _ if is_error => format!("claude reported an error ({subtype})"),
            _ => format!("claude stopped before it finished ({subtype})"),
        };
        read.insert("reason".into(), json!(reason));
    }
    Some(Ok(read))
}

/// `exitState` of an exit: a signal or a nonzero status failed.
fn failed(exit: &Value) -> bool {
    exit.get("signal").is_some() || exit["status"].as_f64().unwrap_or(0.0) != 0.0
}

/// `runResult` at `at`, for `run` as its record is now.
fn result(
    said: &Result<Map<String, Value>, String>,
    run: &Value,
    exit: &Value,
    at: &str,
) -> Option<Map<String, Value>> {
    let agent = run["agent"].as_str()?;
    let how = match (exit.get("signal"), exit.get("status")) {
        (Some(signal), _) => format!("{agent} was killed by {}", signal.as_str()?),
        (None, status) => format!(
            "{agent} exited with status {}",
            crate::js_json::compact(status.unwrap_or(&json!(0)))
        ),
    };
    let duration = || {
        let started = crate::schema::iso_ms(run["startedAt"].as_str()?)?;
        Some(json!((crate::schema::iso_ms(at)? - started).max(0)))
    };
    match said {
        Ok(read) => {
            let mut read = read.clone();
            if read["ok"] == true && failed(exit) {
                read.insert("ok".into(), json!(false));
                read.insert("reason".into(), json!(how));
            }
            Some(read)
        }
        Err(reason) => {
            let mut why = reason.clone();
            if failed(exit) {
                why = format!("{why}; {how}");
            }
            let mut read = Map::new();
            read.insert("ok".into(), json!(false));
            read.insert("output".into(), json!(""));
            read.insert(
                "agentSessionId".into(),
                json!(run["agentSessionId"].as_str().unwrap_or_default()),
            );
            read.insert("durationMs".into(), duration()?);
            read.insert("reason".into(), json!(why));
            Some(read)
        }
    }
}

/// `endRun` after the exit is on the record: the session ended, the window closed, the input
/// removed, the output compacted, and `opening` finished. What fails past the record's end is
/// core's warning, which tmux drops.
pub fn finish(
    run: &Run,
    call: &Call,
    dir: &Path,
    exited: &Map<String, Value>,
    pane: Option<&Value>,
    opening: Option<&crate::session_receipt::Opening>,
) -> Option<()> {
    let id = exited["id"].as_str()?;
    let record = Value::Object(exited.clone());
    let exit = record["events"]
        .as_array()?
        .iter()
        .find(|e| e["type"] == "exited")
        .map(|e| {
            let mut exit = Map::new();
            for key in ["status", "signal"] {
                if let Some(v) = e.get(key) {
                    exit.insert(key.into(), v.clone());
                }
            }
            Value::Object(exit)
        })?;
    let at = crate::state::now_iso();
    let read = result(&run.said, &record, &exit, &at)?;
    let ok = read["ok"] == true;
    let state = if ok { "done" } else { "failed" };
    let ended = crate::records::update(dir, id, |current| {
        if current.contains_key("endedAt") {
            return Vec::new();
        }
        let mut patch: crate::records::Patch = vec![("endedAt", Some(json!(at)))];
        if read["agentSessionId"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
        {
            patch.push(("agentSessionId", Some(read["agentSessionId"].clone())));
        }
        if !ok {
            let reason = read["reason"].as_str().unwrap_or("run failed");
            patch.push(("runFailure", Some(json!(reason))));
        }
        let last = json!({"state": state, "confidence": 1, "at": at, "source": "mesa"});
        patch.push(("lastState", Some(last)));
        patch
    })?
    .ok()?;
    // killIfThere: a window gone since is the goal.
    if pane.is_some() {
        let socket = crate::tmux::socket(call)?;
        let target = (
            exited["tmux"]["session"].as_str()?,
            exited["tmux"]["window"].as_str()?,
        );
        let _ = crate::tmux::on_window(&socket, target, "kill-window", &[]);
    }
    let _ = std::fs::remove_file(&run.input);
    compact(&run.output);
    let Some(opening) = opening else {
        return Some(());
    };
    let redact = |text: &str| crate::redact::payload(&json!(text), &run.home, &run.secrets, None);
    let (_, mut outputs) = crate::session_receipt::end_of(&ended);
    outputs.insert("agentSessionId".into(), read["agentSessionId"].clone());
    outputs.insert("durationMs".into(), read["durationMs"].clone());
    outputs.insert("output".into(), redact(run.output.to_str()?));
    if let Some(reason) = read.get("reason").and_then(Value::as_str) {
        outputs.insert("reason".into(), redact(reason));
    }
    let status = if ok { "ok" } else { "failed" };
    let ended_at = ended["endedAt"].as_str().unwrap_or(&at);
    crate::session_receipt::update(
        opening,
        ended_at,
        status,
        read.get("costUsd").cloned(),
        outputs,
    )
}

/// `compactRunOutput`: a stream cut to its last result line.
fn compact(file: &Path) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    let lines: Vec<&str> = text
        .trim_matches(crate::schema::is_js_space)
        .split('\n')
        .collect();
    if lines.len() < 2 {
        return;
    }
    let result = lines.iter().rev().find(|line| {
        serde_json::from_str::<Value>(line).is_ok_and(|v| v.is_object() && v["type"] == "result")
    });
    if let Some(line) = result {
        let _ = crate::state::write_atomic(file, format!("{line}\n").as_bytes(), 0o600);
    }
}
