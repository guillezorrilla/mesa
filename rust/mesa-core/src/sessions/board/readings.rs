//! sessions/signals/readings.ts `refreshReadings`: what a session's agent says of it now, read as
//! that agent reads it, kept on its record: its context use (agents/claude/context-use.ts,
//! agents/codex/context-use.ts), and for Claude Code its branch and a folder it moved to
//! (agents/claude/transcripts.ts `claudeBranch`, `claudeFolder`). `None` is unsure: a time V8
//! may read another way, a line serde_json and JSON.parse could read apart.

use std::path::Path;

use serde_json::{Value, json};

use crate::sessions::native::history::{env_dir, home, parsed};
use crate::sessions::record::store::{GENERAL_PROJECT, Patch};
use crate::shared::file_ends::last_matching_line;

/// How far back from a transcript's end its branch and folder are looked for.
const NAME_TAIL: u64 = 1 << 20;

/// The fields of record `r` its agent's readings change, as refreshReadings writes them: none for
/// a terminal, a session not yet named, or a reading that does not fit the record (its update
/// throws, so the last reading stays).
pub fn changes(r: &Value) -> Option<Patch> {
    let agent = r["agent"].as_str()?;
    let Some(id) = r["agentSessionId"].as_str().filter(|s| !s.is_empty()) else {
        return Some(Vec::new());
    };
    if !crate::agents::command::supports(agent, "context") {
        return Some(Vec::new());
    }
    let file = crate::usage::readers::transcript(agent, id)?;
    let context = match (&file, agent) {
        (None, _) => None,
        (Some(f), "claude") => claude_context(f)?,
        (Some(f), "antigravity") => antigravity_context(f)?,
        (Some(f), _) => codex_context(f)?,
    };
    let mut patch: Patch = Vec::new();
    let text = |v: &Option<Value>| v.as_ref().map(crate::shared::formats::js_json::compact);
    if text(&context) != text(&r.get("context").cloned()) {
        if let Some(c) = &context {
            let fits = c["at"]
                .as_str()
                .is_some_and(crate::shared::formats::schema::iso_offset)
                && c["used"].as_f64().is_some_and(|u| u >= 0.0)
                && c["window"]
                    .as_f64()
                    .is_some_and(|w| w.fract() == 0.0 && w > 0.0 && w <= 9_007_199_254_740_991.0);
            if !fits {
                return Some(Vec::new());
            }
        }
        patch.push(("context", context));
    }
    if agent == "claude"
        && let Some(file) = &file
    {
        if let Some(branch) = claude_branch(file)?
            && r["gitBranch"].as_str() != Some(branch.as_str())
        {
            patch.push(("gitBranch", Some(json!(branch))));
        }
        if let Some((path, back)) = claude_folder(file)? {
            let started = r.get("adopted").is_none() && r["project"] != GENERAL_PROJECT;
            let cwd = (!(back && started)).then_some(path);
            if cwd.as_deref() != r["cwd"].as_str() {
                patch.push(("cwd", cwd.map(Value::String)));
            }
        }
    }
    Some(patch)
}

/// `Math.round`: halves up, toward +Infinity.
fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `used`: input in percent of the window, to two places, as core rounds it.
fn percent(tokens: f64, window: f64) -> Value {
    crate::shared::formats::js_json::number(js_round(10_000.0 * tokens / window) / 100.0)
}

/// `nativeWindow`: 1M for Opus 4.7, Sonnet 5 and Haiku 5.5 and later, and Fable; 200k for the other
/// Claude models; none for anything else.
pub(crate) fn native_window(model: &str) -> Option<f64> {
    let rest = model.strip_prefix("claude-")?;
    let (family, rest) = rest.split_once('-')?;
    if !["opus", "sonnet", "haiku", "fable"].contains(&family) {
        return None;
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let major: f64 = rest[..digits].parse().ok()?;
    let rest = &rest[digits..];
    let ends = |s: &str| s.is_empty() || s.starts_with('-');
    // (?:-(\d{1,2}))?(?:-|$), two digits tried before one.
    let minor = rest.strip_prefix('-').and_then(|after| {
        let run = after.bytes().take_while(u8::is_ascii_digit).count();
        (1..=run.min(2))
            .rev()
            .find(|n| ends(&after[*n..]))
            .and_then(|n| after[..n].parse::<f64>().ok())
    });
    if minor.is_none() && !ends(rest) {
        return None;
    }
    let minor = minor.unwrap_or(0.0);
    let at = |x: f64, y: f64| major > x || (major == x && minor >= y);
    let million = family == "fable"
        || (family == "opus" && at(4.0, 7.0))
        || (family == "sonnet" && at(5.0, 0.0))
        || (family == "haiku" && at(5.0, 5.0));
    Some(if million { 1_000_000.0 } else { 200_000.0 })
}

/// `claudeContext`: the last main-chain reply's input tokens in percent of its model's window,
/// held to 200k when the environment or Claude Code's settings say so; none after a compaction.
pub(crate) fn claude_context(file: &Path) -> Option<Option<Value>> {
    let found = last_matching_line(file, None, |line| {
        if !line.contains("compact_boundary")
            && !(line.contains("\"assistant\"") && line.contains("\"usage\""))
        {
            return Some(None);
        }
        let Some(entry) = parsed(line)? else {
            return Some(None);
        };
        if entry.get("type").and_then(Value::as_str) == Some("system")
            && entry.get("subtype").and_then(Value::as_str) == Some("compact_boundary")
        {
            return Some(Some(None));
        }
        let message = entry.get("message");
        let usage = match message.and_then(|m| m.get("usage")) {
            None | Some(Value::Null) | Some(Value::Bool(false)) => return Some(None),
            Some(Value::String(s)) if s.is_empty() => return Some(None),
            Some(Value::Number(n)) if n.as_f64() == Some(0.0) => return Some(None),
            Some(u) => u.clone(),
        };
        if entry.get("type").and_then(Value::as_str) != Some("assistant") {
            return Some(None);
        }
        let model = message.and_then(|m| m.get("model")).and_then(Value::as_str);
        let at = entry.get("timestamp").and_then(Value::as_str);
        let sidechain = entry.get("isSidechain") == Some(&Value::Bool(true));
        let (Some(model), Some(at)) = (model, at) else {
            return Some(None);
        };
        // `<synthetic>`: a line Claude Code wrote itself, with no tokens, not a reply.
        if sidechain || model == "<synthetic>" {
            return Some(None);
        }
        let count = |k: &str| usage.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let tokens = count("input_tokens")
            + count("cache_creation_input_tokens")
            + count("cache_read_input_tokens");
        // perTurnEffort ?? effort: null falls through as undefined does.
        let effort = match entry.get("perTurnEffort") {
            None | Some(Value::Null) => entry.get("effort"),
            e => e,
        };
        let effort = effort.and_then(Value::as_str).filter(|e| !e.is_empty());
        Some(Some(Some((
            model.to_owned(),
            tokens,
            at.to_owned(),
            effort.map(str::to_owned),
        ))))
    })
    .ok()?;
    let Some(Some((model, tokens, at, effort))) = found? else {
        return Some(None);
    };
    let Some(native) = native_window(&model) else {
        return Some(None);
    };
    let settings = settings_env();
    let on = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .is_some_and(|s| !["", "0", "false"].contains(&s.to_lowercase().as_str()))
    };
    let held = [
        "CLAUDE_CODE_DISABLE_1M_CONTEXT",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
        "CLAUDE_CODE_USE_FOUNDRY",
    ]
    .iter()
    .any(|name| {
        on(std::env::var(name).ok().map(Value::String).as_ref()) || on(settings.get(*name))
    });
    let window = if held { native.min(200_000.0) } else { native };
    let mut context = json!({"used": percent(tokens, window), "window": window as i64, "at": at, "source": "transcript", "model": model});
    if let Some(effort) = effort {
        context["effort"] = json!(effort);
    }
    Some(Some(context))
}

/// `settingsEnv`: the `env` block of Claude Code's user settings, none when they do not read.
fn settings_env() -> serde_json::Map<String, Value> {
    let Some(home) = home() else {
        return serde_json::Map::new();
    };
    let file = env_dir("CLAUDE_CONFIG_DIR", &home, ".claude").join("settings.json");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(mut settings)) => match settings.remove("env") {
            Some(Value::Object(env)) => env,
            _ => serde_json::Map::new(),
        },
        _ => serde_json::Map::new(),
    }
}

/// The last reply's tokens in percent of Antigravity's window, with its model and thinking level.
fn antigravity_context(file: &Path) -> Option<Option<Value>> {
    use crate::agents::antigravity::lines::{WINDOW, model_and_effort};
    let found = last_matching_line(file, None, |line| {
        if !line.contains("\"input_tokens\"") {
            return Some(None);
        }
        let Some(entry) = parsed(line)? else {
            return Some(None);
        };
        let text = |key: &str| entry.get(key).and_then(Value::as_str);
        let (Some(id), Some(at)) = (text("model"), text("created_at")) else {
            return Some(None);
        };
        let count = |key: &str| entry.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        let tokens = count("input_tokens") + count("cache_read_tokens") + count("output_tokens");
        let (model, effort) = model_and_effort(id);
        let mut context = json!({"used": percent(tokens, WINDOW), "window": WINDOW as i64,
            "at": at, "source": "transcript", "model": model});
        if let Some(effort) = effort {
            context["effort"] = json!(effort);
        }
        Some(Some(context))
    });
    found.ok()?
}

/// `codexContext`: the rollout's last token count, with the model and effort of the turn before it.
fn codex_context(file: &Path) -> Option<Option<Value>> {
    let mut usage: Option<Value> = None;
    let found = last_matching_line(file, None, |line| {
        if usage.is_none() {
            usage = codex_usage(line)?;
            return Some(None);
        }
        if !line.contains("\"turn_context\"") {
            return Some(None);
        }
        let Some(entry) = parsed(line)? else {
            return Some(None);
        };
        if entry.get("type").and_then(Value::as_str) != Some("turn_context") {
            return Some(None);
        }
        let mut merged = usage.clone()?;
        for key in ["model", "effort"] {
            if let Some(v) = entry
                .get("payload")
                .and_then(|p| p.get(key))
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
            {
                merged[key] = json!(v);
            }
        }
        Some(Some(merged))
    })
    .ok()?;
    Some(found?.or(usage))
}

/// codex/context-use.ts `usageIn`: one token count line's reading.
fn codex_usage(line: &str) -> Option<Option<Value>> {
    if !line.contains("\"token_count\"") {
        return Some(None);
    }
    let Some(entry) = parsed(line)? else {
        return Some(None);
    };
    let info = &entry.get("payload").cloned().unwrap_or(Value::Null)["info"];
    let last = &info["last_token_usage"];
    let input = match &last["total_tokens"] {
        Value::Null => &last["input_tokens"],
        v => v,
    };
    let (Some(input), Some(window)) = (input.as_f64(), info["model_context_window"].as_f64())
    else {
        return Some(None);
    };
    let at = entry.get("timestamp").and_then(Value::as_str);
    if entry.get("type").and_then(Value::as_str) != Some("event_msg")
        || entry["payload"]["type"] != "token_count"
        || input < 0.0
        || window <= 0.0
    {
        return Some(None);
    }
    let Some(at) = at else {
        return Some(None);
    };
    // Date.parse of anything but the ISO forms zod keeps is V8's to judge.
    if !crate::shared::formats::schema::iso_offset(at) {
        return None;
    }
    Some(Some(
        json!({"used": percent(input, window), "window": crate::shared::formats::js_json::number(window), "at": at, "source": "transcript"}),
    ))
}

/// `claudeBranch`: the `gitBranch` on the last line naming a cwd, empty when it names none.
fn claude_branch(file: &Path) -> Option<Option<String>> {
    last_matching_line(file, Some(NAME_TAIL), |line| {
        if !line.contains("\"cwd\"") {
            return Some(None);
        }
        let Some(entry) = parsed(line)? else {
            return Some(None);
        };
        if !entry.get("cwd").is_some_and(Value::is_string) {
            return Some(None);
        }
        let branch = entry
            .get("gitBranch")
            .and_then(Value::as_str)
            .map_or("", crate::shared::formats::schema::js_trim);
        Some(Some(branch.to_owned()))
    })
    .ok()?
}

/// `claudeFolder`: the folder a `worktree-state` line says the agent moved to, read from the end;
/// past a null one (it left), the `originalCwd` it went back to.
fn claude_folder(file: &Path) -> Option<Option<(String, bool)>> {
    let mut back = false;
    last_matching_line(file, Some(NAME_TAIL), |line| {
        if !line.contains("\"worktree-state\"") {
            return Some(None);
        }
        let state = parsed(line)?.and_then(|e| e.get("worktreeSession").cloned());
        if state == Some(Value::Null) {
            back = true;
        }
        let key = if back { "originalCwd" } else { "worktreePath" };
        let path = state
            .as_ref()
            .and_then(|s| s.get(key))
            .and_then(Value::as_str);
        Some(path.map(|p| (p.to_owned(), back)))
    })
    .ok()?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_by_model_as_core_reads_them() {
        assert_eq!(native_window("claude-opus-4-7"), Some(1_000_000.0));
        assert_eq!(native_window("claude-opus-4-6-20250101"), Some(200_000.0));
        assert_eq!(native_window("claude-sonnet-4-20250514"), Some(200_000.0));
        assert_eq!(native_window("claude-sonnet-5"), Some(1_000_000.0));
        assert_eq!(native_window("claude-opus-45"), Some(1_000_000.0));
        assert_eq!(native_window("claude-opus-4-123"), Some(200_000.0));
        assert_eq!(native_window("claude-fable-1"), Some(1_000_000.0));
        assert_eq!(native_window("claude-haiku-5-5"), Some(1_000_000.0));
        assert_eq!(native_window("claude-haiku-4-5"), Some(200_000.0));
        assert_eq!(native_window("claude-opus-45x"), None);
        assert_eq!(native_window("gpt-5"), None);
        assert_eq!(js_round(2.5), 3.0);
    }
}
