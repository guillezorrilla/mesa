//! A Structured session's model, effort and permission mode (sessions/host/controls.ts, ADR-0029,
//! #1201): `mesa sessions controls` reads them as its agent last confirmed them in its journal
//! (`readControls`, with control-choices.ts `agentModes`), and `mesa sessions model` and `mesa
//! sessions mode` change them through its host and wait for Claude's confirmation
//! (`applyControls`, recorded as sessions/service/windows.ts `setControls` records it: no receipt).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::antigravity::lines::model_and_effort;
use crate::agents::permission_modes::{CODEX_PRESETS, modes, record_defaults};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// launch-flags.ts CLAUDE_MODEL_ALIASES.
const CLAUDE_MODEL_ALIASES: [&str; 4] = ["opus", "sonnet", "haiku", "fable"];
/// What an Antigravity started with `--dangerously-skip-permissions` runs in, whatever mode it names.
const SKIPS: &str = "skip-permissions";
/// control-choices.ts CLAUDE_MODES, in Claude Desktop's order.
const CLAUDE_MODES: [&str; 5] = ["auto", "manual", "acceptEdits", "plan", "bypassPermissions"];
/// How long a change waits for the agent to confirm it, and how often it looks.
const CONFIRM_MS: u64 = 10_000;
const POLL_MS: u64 = 25;

/// control-choices.ts `agentModes`: the modes each agent offers, the risky one only to a session
/// that started with it.
fn agent_modes(agent: &str, started: Option<&str>) -> Vec<&'static str> {
    let (risky, all): (&str, Vec<&'static str>) = match agent {
        "claude" => ("bypassPermissions", CLAUDE_MODES.to_vec()),
        "codex" => ("full-access", modes(agent)),
        // Its one that skips the checks is a start flag, not a mode, and no mode undoes it.
        _ if started == Some(SKIPS) => (SKIPS, vec![SKIPS]),
        _ => ("", modes(agent)),
    };
    all.into_iter()
        .filter(|m| *m != risky || started == Some(risky))
        .collect()
}

/// `availableModels`: the models a `/model` reply lists (`Available: sonnet, opus, or a full model
/// ID.`), none when it lists none.
fn available_models(text: &str) -> Vec<String> {
    let Some(line) = text
        .lines()
        .find_map(|l| l.split_once("Available: ").map(|(_, r)| r))
    else {
        return Vec::new();
    };
    let line = line.strip_suffix('.').unwrap_or(line);
    let line = line
        .strip_suffix(" or a full model ID")
        .map(|l| l.strip_suffix(',').unwrap_or(l))
        .unwrap_or(line);
    line.split(", ")
        .filter(|m| !m.is_empty() && !m.chars().any(char::is_whitespace))
        .map(str::to_owned)
        .collect()
}

/// EFFORT_SET: the level of a `Set effort level to <level>` reply.
fn effort_set(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("Set effort level to ")?;
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// `syntheticText`: a reply Claude Code wrote itself for a slash command, its text blocks joined.
pub(crate) fn synthetic_text(e: &Value) -> Option<String> {
    if e["type"] != "assistant" || e["message"]["model"] != "<synthetic>" {
        return None;
    }
    Some(match &e["message"]["content"] {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .map(|b| {
                if b["type"] == "text" {
                    b["text"].as_str().unwrap_or_default()
                } else {
                    ""
                }
            })
            .collect(),
        _ => String::new(),
    })
}

/// `journalEntries`: each line's `sent` object, or the event the agent printed.
enum Entry {
    Sent(Value),
    Event(Value),
}

fn entries(lines: &[&str]) -> Vec<Entry> {
    lines
        .iter()
        .filter_map(|line| match crate::shared::formats::js_json::parse(line) {
            Some(Some(entry)) => Some(entry),
            _ => None,
        })
        .filter_map(|mut entry| {
            if crate::shared::formats::js_json::truthy(&entry["sent"]) {
                Some(Entry::Sent(entry["sent"].take()))
            } else {
                entry.get_mut("event").map(|e| Entry::Event(e.take()))
            }
        })
        .collect()
}

/// When a journal line was written; empty for one that does not say.
fn said_at(line: &str) -> String {
    let entry = crate::shared::formats::js_json::parse(line).flatten();
    entry
        .and_then(|e| Some(e.get("at")?.as_str()?.to_owned()))
        .unwrap_or_default()
}

/// `structuredAgent`: a Structured session's agent; others refused as usage.
fn structured_agent(r: &Map<String, Value>) -> Result<&'static str, Failure> {
    let id = r.get("id").and_then(Value::as_str).unwrap_or_default();
    let agent = match r.get("agent").and_then(Value::as_str) {
        Some("claude") => "claude",
        Some("codex") => "codex",
        Some("antigravity") => "antigravity",
        _ => "",
    };
    if r.get("view").and_then(Value::as_str) != Some("structured") || agent.is_empty() {
        return Err(Failure::new(
            "usage",
            format!(
                "session {id} is not in Structured view; mesa sessions view {id} structured first"
            ),
        ));
    }
    Ok(agent)
}

/// The launch mode until the agent confirms its settings.
fn launch_mode(agents: &Value, r: &Map<String, Value>) -> Option<String> {
    let text = |k: &str| r.get(k).and_then(Value::as_str).filter(|v| !v.is_empty());
    let agent = text("agent")?;
    let defaults = record_defaults(agents, r);
    if agent == "codex" {
        return crate::agents::permission_modes::codex_preset(&defaults[agent]).map(str::to_owned);
    }
    if agent == "antigravity" && defaults[agent]["skipPermissions"] == true {
        return Some(SKIPS.into());
    }
    if text("mode").is_some() {
        return Some("plan".into());
    }
    if agent == "antigravity" {
        return defaults[agent]["mode"].as_str().map(str::to_owned);
    }
    let claude = &defaults["claude"];
    if crate::shared::formats::js_json::truthy(&claude["skipPermissions"]) {
        return Some("bypassPermissions".into());
    }
    claude["permissionMode"].as_str().map(str::to_owned)
}

/// `readControls`: session `r`'s controls from its journal's `lines`, its record's model and
/// effort first, and the mode it was `launched` in until the journal names one.
pub fn read_controls(
    r: &Map<String, Value>,
    lines: &[&str],
    launched: Option<&str>,
) -> Result<Map<String, Value>, Failure> {
    let agent = structured_agent(r)?;
    let (claude, codex) = (agent == "claude", agent == "codex");
    let mut c = Map::new();
    c.insert("session".into(), r["id"].clone());
    c.insert("agent".into(), json!(agent));
    for key in ["model", "effort"] {
        if let Some(v) = r
            .get(key)
            .filter(|v| crate::shared::formats::js_json::truthy(v))
        {
            c.insert(key.into(), v.clone());
        }
    }
    let models: Vec<&str> = if claude {
        CLAUDE_MODEL_ALIASES.to_vec()
    } else {
        Vec::new()
    };
    c.insert("models".into(), json!(models));
    let efforts = crate::agents::command::efforts(agent);
    c.insert("efforts".into(), json!(efforts));
    c.insert("modes".into(), json!([]));
    if claude {
        // Claude Code's own default on its paid plans; Codex names its own in its model list.
        c.insert("defaultModel".into(), json!("opus"));
    }
    // Claude names its ask-each-time mode `default` in events and takes it back as `manual`.
    let set_mode = |c: &mut Map<String, Value>, mode: &str| {
        let mode = if claude && mode == "default" {
            "manual"
        } else {
            mode
        };
        c.insert("mode".into(), json!(mode));
        if c.get("defaultMode").is_none() {
            c.insert("defaultMode".into(), json!(mode));
        }
    };
    if let Some(mode) = launched {
        set_mode(&mut c, mode);
    }
    // A mode from before its last start in place is not what this one was launched in.
    let since = super::mode_kept::started_at(r);
    let earlier = lines.partition_point(|line| said_at(line).as_str() < since);
    let (before, now) = lines.split_at(earlier);
    let all = entries(before).into_iter().map(|e| (false, e));
    let all = all.chain(entries(now).into_iter().map(|e| (true, e)));
    let mut asked: Option<String> = None;
    for (fresh, entry) in all {
        if !fresh && codex {
            if let Entry::Event(e) = entry {
                codex_limits(&mut c, &e);
            }
            continue;
        }
        let e = match entry {
            Entry::Sent(sent) => {
                asked = (sent["type"] == "user")
                    .then(|| {
                        sent["text"]
                            .as_str()
                            .map(|t| crate::shared::formats::schema::js_trim(t).to_owned())
                    })
                    .flatten();
                if codex && sent["type"] == "model" {
                    for key in ["model", "effort"] {
                        if let Some(v) = sent[key].as_str() {
                            c.insert(key.into(), json!(v));
                        }
                    }
                }
                // Codex takes a preset at its next turn: the host's word is all there is to read.
                if codex
                    && sent["type"] == "mode"
                    && let Some(mode) = sent["mode"].as_str()
                {
                    set_mode(&mut c, mode);
                }
                continue;
            }
            Entry::Event(e) => e,
        };
        if codex {
            codex_event(&mut c, &e, &set_mode, r.contains_key("permissionMode"));
            continue;
        }
        match (e["type"].as_str(), e["subtype"].as_str()) {
            (Some("system"), Some("init")) => {
                if let Some(model) = e["model"].as_str().filter(|m| fresh && !m.is_empty()) {
                    c.insert("model".into(), json!(model));
                }
                if let Some(mode) = e["permissionMode"]
                    .as_str()
                    .filter(|m| fresh && !m.is_empty())
                {
                    set_mode(&mut c, mode);
                }
            }
            (Some("system"), Some("status")) => {
                if let Some(mode) = e["permissionMode"].as_str().filter(|_| fresh) {
                    set_mode(&mut c, mode);
                }
            }
            (Some("control_response"), _) if fresh && e["response"]["subtype"] == "success" => {
                let response = &e["response"]["response"];
                if let Some(model) = response["model"].as_str() {
                    c.insert("model".into(), json!(model));
                }
                if let Some(mode) = response["mode"].as_str() {
                    set_mode(&mut c, mode);
                }
                // Antigravity's alone: Claude Code says an effort in its reply to `/effort`.
                if let Some(effort) = response["effort"].as_str() {
                    c.insert("effort".into(), json!(effort));
                }
                if agent == "antigravity" && response.get("effort") == Some(&Value::Null) {
                    c.remove("effort");
                }
                antigravity_models(&mut c, response);
            }
            _ => {}
        }
        let Some(text) = synthetic_text(&e) else {
            continue;
        };
        if let Some(effort) = effort_set(&text).filter(|_| fresh) {
            c.insert("effort".into(), json!(effort));
        }
        let asked = asked.take();
        if asked.as_deref() == Some("/usage") {
            if let Some(report) = crate::usage::limits::plan_usage::parse(&text) {
                c.insert("usageReport".into(), report);
            } else {
                c.remove("usageReport");
            }
            c.insert("usage".into(), json!(text));
        }
        let models = if asked.as_deref() == Some("/model") {
            available_models(&text)
        } else {
            Vec::new()
        };
        if !models.is_empty() {
            c.insert("models".into(), json!(models));
        }
    }
    // Started without one, Codex runs its model's own.
    let own = c.get("model").and_then(Value::as_str);
    let own = own.filter(|_| codex && c.get("effort").is_none());
    if let Some(effort) = own.and_then(|m| codex_default_effort(lines, m)) {
        c.insert("effort".into(), json!(effort));
    }
    let started = c
        .get("defaultMode")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let active_full_access = codex && c.get("mode").is_some_and(|m| m == "full-access");
    let offered = if active_full_access {
        Some("full-access")
    } else {
        started.as_deref()
    };
    c.insert("modes".into(), json!(agent_modes(agent, offered)));
    // What its model takes, by its own list.
    let own = c.get("model").and_then(Value::as_str).map(str::to_owned);
    let own = own.and_then(|m| Some(c.get("modelEfforts")?.get(&m)?.clone()));
    if let Some(efforts) = own {
        c.insert("efforts".into(), efforts);
    }
    if launched == Some(SKIPS) {
        c.insert("mode".into(), json!(SKIPS));
    }
    Ok(c)
}

/// The limits of the plan a Codex app-server line reads out, each in the place of the last of its name:
/// an update leaves out what did not change.
fn codex_limits(c: &mut Map<String, Value>, e: &Value) {
    use crate::usage::limits::codex_snapshot::{account_reading, rate_limits, reading};
    let read = match e.get("method") {
        None => rate_limits(e).and_then(|_| account_reading(&e["result"])),
        Some(_) => rate_limits(e).and_then(reading),
    };
    let Some(read) = read else { return };
    let mut limits = c
        .get("limits")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for limit in read["limits"].as_array().into_iter().flatten() {
        let row = limit_row(limit);
        match limits.iter_mut().find(|l| l["label"] == row["label"]) {
            Some(kept) => *kept = row,
            None => limits.push(row),
        }
    }
    c.insert("limits".into(), json!(limits));
}

/// A limit of a Plan limits reading as the controls show it.
fn limit_row(limit: &Value) -> Value {
    let mut row = json!({"label": limit["label"], "usedPercent": limit["percent"]});
    if let Some(resets) = limit.get("resets") {
        row["resetsAt"] = resets.clone();
    }
    row
}

/// Antigravity's limits by the profile's newest reading (usage/polling/antigravity_poll.rs), as its
/// sessions say none; empty when there is no reading.
fn antigravity_limits(call: &Call) -> Vec<Value> {
    let file = crate::usage::limits::plan_limits::file(call);
    let read = crate::shared::state::read_object(&file);
    let agent = [("antigravity", Value::Null)];
    let now = crate::shared::state::now_ms();
    let entries = crate::usage::limits::entries::entries(&read, &agent, now);
    let limits = entries[0]["limits"].as_array().into_iter().flatten();
    limits.map(limit_row).collect()
}

/// Why the model the Antigravity of `c` runs does not take `effort`; another `model` says its own
/// levels only once it runs, so Antigravity answers for that one.
fn antigravity_refusal(
    c: &Map<String, Value>,
    model: Option<&str>,
    effort: Option<&str>,
) -> Option<String> {
    let (effort, runs) = (effort?, c.get("model").and_then(Value::as_str));
    if model.is_some_and(|m| Some(model_and_effort(m).0) != runs) {
        return None;
    }
    let efforts = c.get("efforts")?.as_array()?;
    let efforts: Vec<&str> = efforts.iter().filter_map(Value::as_str).collect();
    let runs = runs.unwrap_or("antigravity");
    match efforts.is_empty() {
        true => Some(format!("{runs} takes no --effort")),
        false => (!efforts.contains(&effort)).then(|| {
            let efforts = efforts.join(", ");
            format!("{runs} --effort is one of {efforts}, not {effort}")
        }),
    }
}

/// Why the running Codex of `c` does not take `model` or `effort`, by its own list; none before it
/// gave one. Its models' efforts differ, so an effort is one of those of the model it is for.
fn codex_refusal(
    c: &Map<String, Value>,
    model: Option<&str>,
    effort: Option<&str>,
) -> Option<String> {
    let listed = |v: Option<&Value>| -> Vec<String> {
        let list = v.and_then(Value::as_array).into_iter().flatten();
        list.filter_map(|v| v.as_str().map(str::to_owned)).collect()
    };
    let models = listed(c.get("models"));
    if let Some(m) = model.filter(|m| !models.is_empty() && !models.iter().any(|l| l == m)) {
        let models = models.join(", ");
        return Some(format!("this Codex has no model {m}; it takes {models}"));
    }
    let (effort, of) = (effort?, model.or(c.get("model").and_then(Value::as_str))?);
    let efforts = listed(c.get("modelEfforts").and_then(|all| all.get(of)));
    (!efforts.is_empty() && !efforts.iter().any(|e| e == effort)).then(|| {
        let efforts = efforts.join(", ");
        format!("{of} --effort is one of {efforts}, not {effort}")
    })
}

/// The effort Codex's `model` starts with, by the model list in the journal `text`, when it does not
/// take the one the session has: the next turn would fail on that.
fn codex_effort_for(c: &Map<String, Value>, text: &str, model: &str) -> Option<String> {
    let has = c.get("effort").and_then(Value::as_str)?;
    codex_refusal(c, Some(model), Some(has))?;
    codex_default_effort(&crate::sessions::host::session::journal_lines(text), model)
}

/// The effort Codex's `model` starts with, by the last model list in the journal's `lines`.
fn codex_default_effort(lines: &[&str], model: &str) -> Option<String> {
    let lists = entries(lines);
    let rows = lists.into_iter().rev().find_map(|entry| match entry {
        Entry::Event(e) if e["id"].as_str()?.starts_with("model/list#") => {
            e["result"]["data"].as_array().cloned()
        }
        _ => None,
    })?;
    let row = rows.iter().find(|m| m["id"] == model)?;
    row["defaultReasoningEffort"].as_str().map(str::to_owned)
}

/// The models and thinking levels an Antigravity session offers (agents/antigravity/acp.rs), when it says them.
fn antigravity_models(c: &mut Map<String, Value>, response: &Value) {
    if response["efforts"].as_array().is_some_and(Vec::is_empty) {
        c.remove("effort");
    }
    for key in ["models", "efforts"] {
        let Some(options) = response[key].as_array() else {
            continue;
        };
        let ids: Vec<&Value> = options.iter().map(|o| &o["value"]).collect();
        c.insert(key.into(), json!(ids));
        if key == "models" {
            let label = |o: &Value| Some((o["value"].as_str()?.to_owned(), o["name"].clone()));
            c.insert(
                "modelLabels".into(),
                options.iter().filter_map(label).collect(),
            );
        }
    }
}

/// Whether `c` names model `id` among its own.
fn labelled(c: &Map<String, Value>, id: &str) -> bool {
    c.get("modelLabels").is_some_and(|l| l.get(id).is_some())
}

/// A Codex app-server line as readControls reads it: a thread's model and preset, the model list, its
/// plan's limits. A `fixed` preset, a bot's or a share's, is what each new process starts in again.
fn codex_event(
    c: &mut Map<String, Value>,
    e: &Value,
    set_mode: &dyn Fn(&mut Map<String, Value>, &str),
    fixed: bool,
) {
    codex_limits(c, e);
    // parseAppServerLine: a response to Mesa's request `<method>#<n>`, with no error.
    if e.get("method").is_some() || e.get("id").is_none() || e["error"].is_object() {
        return;
    }
    let id = crate::sessions::host::client::js_string(&e["id"]);
    let method = id.split('#').next().unwrap_or_default();
    let result = &e["result"];
    match method {
        "thread/start" | "thread/resume" | "thread/fork" => {
            if result["thread"]["id"].as_str().is_none_or(str::is_empty) {
                return;
            }
            if let Some(model) = result["model"].as_str().filter(|m| !m.is_empty())
                && c.get("model").is_none()
            {
                c.insert("model".into(), json!(model));
            }
            if let Some(effort) = result["reasoningEffort"].as_str()
                && c.get("effort").is_none()
            {
                c.insert("effort".into(), json!(effort));
            }
            let policy = result["approvalPolicy"].as_str();
            let sandbox = result["sandbox"]["type"].as_str();
            let preset = CODEX_PRESETS
                .iter()
                .find(|p| Some(p.1) == policy && Some(p.2) == sandbox);
            if let Some(preset) = preset {
                let mode = c.get("mode");
                if mode.is_none() || fixed && mode.is_some_and(|m| m != "plan") {
                    set_mode(c, preset.0);
                }
                // What it was given before its thread opened is not what it started in.
                c.insert("defaultMode".into(), json!(preset.0));
            }
        }
        "model/list" => {
            let models: Vec<(String, String, bool)> = result["data"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| {
                    let id = m["id"].as_str().filter(|i| !i.is_empty())?;
                    if m["hidden"] == true {
                        return None;
                    }
                    let name = m["displayName"]
                        .as_str()
                        .filter(|n| !n.is_empty())
                        .unwrap_or(id);
                    Some((id.to_owned(), name.to_owned(), m["isDefault"] == true))
                })
                .collect();
            c.insert(
                "models".into(),
                json!(models.iter().map(|m| &m.0).collect::<Vec<_>>()),
            );
            let labels: Map<String, Value> =
                models.iter().map(|m| (m.0.clone(), json!(m.1))).collect();
            c.insert("modelLabels".into(), Value::Object(labels));
            let efforts = result["data"].as_array().into_iter().flatten();
            let efforts = efforts.filter_map(|m| {
                let id = m["id"].as_str().filter(|id| labelled(c, id))?;
                let efforts = m["supportedReasoningEfforts"].as_array()?;
                let own: Vec<&Value> = efforts.iter().map(|e| &e["reasoningEffort"]).collect();
                Some((id.to_owned(), json!(own)))
            });
            let efforts: Map<String, Value> = efforts.collect();
            c.insert("modelEfforts".into(), Value::Object(efforts));
            if let Some(fallback) = models.iter().find(|m| m.2) {
                c.insert("defaultModel".into(), json!(fallback.0));
            }
        }
        _ => {}
    }
}

/// The CLI's `controlsText`: model, effort, mode on one line.
fn controls_text(c: &Map<String, Value>) -> String {
    let text = |k: &str| c.get(k).and_then(Value::as_str).filter(|v| !v.is_empty());
    let mut parts = vec![text("model").unwrap_or("model unknown").to_owned()];
    if let Some(q) = text("effortQueued") {
        parts.push(format!("effort {q} after this turn"));
    } else if let Some(e) = text("effort") {
        parts.push(format!("effort {e}"));
    }
    if let Some(m) = text("mode") {
        parts.push(format!("mode {m}"));
    }
    format!(
        "{}: {}",
        text("session").unwrap_or_default(),
        parts.join(", ")
    )
}

/// Session `id`'s record (store.get) and journal lines' text.
fn read(call: &Call, id: &str) -> Result<(Map<String, Value>, String), Failure> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let r = crate::sessions::record::store::record(Path::new(&dir), id)?;
    let journal = crate::sessions::host::session::journal_file(call, id);
    let text = crate::sessions::host::session::read_journal(&journal)
        .ok_or_else(|| Failure::internal(format!("session {id}'s journal does not read")))?;
    Ok((r, text))
}

/// The folder Claude session `r` reads its own settings from; none for Codex or a folder that is gone.
fn claude_folder(call: &Call, r: &Map<String, Value>) -> Option<PathBuf> {
    if r.get("agent").and_then(Value::as_str) != Some("claude") {
        return None;
    }
    let project = r.get("project").and_then(Value::as_str)?;
    let dir = crate::sessions::start::launch::project_dir(call, project)?.ok()?;
    crate::sessions::start::launch::folder_of(r, dir.as_deref())
        .ok()
        .map(PathBuf::from)
}

/// What Mesa did not choose for Claude session `r`, Claude takes from its own settings (`saved`):
/// it names them only once its first turn starts, so they stand until its journal does.
fn fill_saved(
    r: &mut Map<String, Value>,
    launched: &mut Option<String>,
    saved: &Map<String, Value>,
) {
    for (key, from) in [("model", "model"), ("effort", "effortLevel")] {
        let chosen = r
            .get(key)
            .is_some_and(crate::shared::formats::js_json::truthy);
        if let Some(v) = saved.get(from).filter(|v| !chosen && *v != "default") {
            r.insert(key.into(), v.clone());
        }
    }
    if launched.is_none() {
        *launched = saved
            .get("permissionMode")
            .and_then(Value::as_str)
            .map(str::to_owned);
    }
}

/// `sessionControls`: session `id`'s controls as its journal shows them now.
pub(super) fn session_controls(call: &Call, id: &str) -> Result<Map<String, Value>, Failure> {
    let (mut r, text) = read(call, id)?;
    let config = crate::profile::config::opened(call)?;
    let mut launched = launch_mode(&config["agents"], &r);
    if let Some(folder) = claude_folder(call, &r) {
        let keys = ["model", "effortLevel", "permissionMode"].map(String::from);
        let home = crate::profile::context::home();
        let saved = crate::agents::claude::config_values::values(&keys, &folder, Path::new(&home));
        fill_saved(&mut r, &mut launched, &saved);
    }
    let lines = crate::sessions::host::session::journal_lines(&text);
    let mut c = read_controls(&r, &lines, launched.as_deref())?;
    if c["agent"] == "antigravity" {
        let limits = antigravity_limits(call);
        if !limits.is_empty() {
            c.insert("limits".into(), json!(limits));
        }
    }
    Ok(c)
}

/// `mesa sessions controls <session>`.
pub fn controls(call: &Call) -> ExitCode {
    let json = call.json;
    match session_controls(call, call.arg("session")) {
        Ok(c) => {
            let mut text = controls_text(&c);
            if let Some(usage) = c
                .get("usage")
                .and_then(Value::as_str)
                .filter(|u| !u.is_empty())
            {
                text = format!("{text}\n{usage}");
            }
            say_data(json, &Value::Object(c), &text)
        }
        Err(failure) => failure.answer(json),
    }
}

/// `mesa sessions model <session> [model] [--effort]` and `mesa sessions mode <session> <mode>`.
pub fn set(call: &Call) -> ExitCode {
    let json = call.json;
    if let Some(since) = call.values.value("restart-since") {
        return match crate::sessions::start::terminal_model::change(call, since) {
            Ok(data) => say_data(
                json,
                &data,
                &format!("Resumed {} with {}", call.arg("session"), call.arg("model")),
            ),
            Err(failure) => failure.answer(json),
        };
    }
    let (model, effort, mode) = if call.name == "sessions mode" {
        (None, None, call.one("mode"))
    } else {
        (call.one("model"), call.values.value("effort"), None)
    };
    match apply(call, call.arg("session"), model, effort, mode) {
        Ok(c) => {
            let text = controls_text(&c);
            let mut data = Value::Object(c);
            data["receipt"] = Value::Null;
            say_data(json, &data, &text)
        }
        Err(failure) => failure.answer(json),
    }
}

/// `confirmed`: whether the agent's `events` since a change confirm it: `Some(Ok)`, `Some(Err)` with
/// the agent's reason, or `None` while they do not say yet.
fn confirmed(
    events: &[Value],
    model: bool,
    wanted: Option<&str>,
    mode: bool,
) -> Option<Result<(), String>> {
    let (mut model, mut effort, mut mode) = (!model, wanted.is_none(), !mode);
    for e in events {
        if e["type"] == "control_response" {
            let response = &e["response"];
            if response["subtype"] != "success" {
                let reason = response["error"].as_str().unwrap_or("the agent refused it");
                return Some(Err(reason.to_owned()));
            }
            model |= response["response"]["model"].is_string();
            mode |= response["response"]["mode"].is_string();
            // Antigravity confirms a model with the effort it came with, before the one asked.
            effort |= response["response"]["effort"].as_str() == wanted;
        }
        // Only a reply about effort speaks for it: another command's, a /usage say, is not a refusal.
        if let Some(text) = synthetic_text(e)
            && !effort
            && text.to_lowercase().contains("effort")
        {
            if effort_set(&text).is_none() {
                return Some(Err(
                    crate::shared::formats::schema::js_trim(&text).to_owned()
                ));
            }
            effort = true;
        }
    }
    (model && effort && mode).then_some(Ok(()))
}

/// Session `id`'s permission mode changed as `mesa sessions mode` changes it.
pub(crate) fn set_mode(call: &Call, id: &str, mode: &str) -> Result<(), Failure> {
    apply(call, id, None, None, Some(mode)).map(|_| ())
}

/// `applyControls`: session `id`'s model, effort or mode changed through its host, its controls
/// once the agent confirms (Claude, Antigravity) or takes them for its next turn (Codex).
fn apply(
    call: &Call,
    id: &str,
    model: Option<&str>,
    effort: Option<&str>,
    mode: Option<&str>,
) -> Result<Map<String, Value>, Failure> {
    let (record, text) = read(call, id)?;
    let agent = structured_agent(&record)?;
    let antigravity = agent == "antigravity";
    // An id of its with a thinking level asks for both.
    let effort = effort.or(model
        .filter(|_| antigravity)
        .and_then(|m| model_and_effort(m).1));
    if model.is_none() && effort.is_none() && mode.is_none() {
        return Err(Failure::new("usage", "pass a model, an effort or a mode"));
    }
    // A running Codex says itself which efforts each model takes, and Antigravity those of the one it runs.
    let running = match agent == "claude" {
        true => Map::new(),
        false => session_controls(call, id)?,
    };
    let known = antigravity || running.contains_key("modelEfforts");
    let refusal =
        crate::agents::command::session_model_refusal(agent, model, effort.filter(|_| !known));
    if let Some(why) = refusal.or_else(|| match antigravity {
        true => antigravity_refusal(&running, model, effort),
        false => codex_refusal(&running, model, effort),
    }) {
        return Err(Failure::new("usage", why));
    }
    let own = model.and_then(|m| codex_effort_for(&running, &text, m));
    let effort = effort.or(own.as_deref());
    if let Some(mode) = mode {
        let modes = modes(agent);
        if !modes.contains(&mode) {
            let message = format!("mode is one of {}", modes.join(", "));
            return Err(Failure::new("usage", message));
        }
        crate::profile::managed::agents::mode(agent, mode)?;
        let own = record.get("permissionMode");
        if own.is_some_and(|m| *m == crate::agents::permission_modes::READ) {
            let message = "this session's bot only reads, and its mode is set when it starts: change the bot's permissionMode, then mesa bots fresh";
            return Err(Failure::new("usage", message));
        }
        let shared = record.get("permissionMode");
        if shared.is_some_and(|m| *m == crate::agents::permission_modes::SHARED)
            && ["bypassPermissions", "full-access"].contains(&mode)
        {
            let message = "a session started from a share never skips permissions";
            return Err(Failure::new("usage", message));
        }
    }
    let before = crate::sessions::host::session::journal_lines(&text).len();
    let socket =
        Path::new(&crate::profile::context::path_of(call, "hosts")).join(format!("{id}.sock"));
    let unavailable = |why: &str| Failure::new("agent_unavailable", format!("session {id}: {why}"));
    let mut asks = Vec::new();
    let (model, effort) = (model.filter(|m| !m.is_empty()), effort);
    if model.is_some() || effort.is_some_and(|e| !e.is_empty()) {
        let mut ask = json!({"type": "model"});
        if let Some(m) = model {
            ask["model"] = json!(m);
        }
        if let Some(e) = effort.filter(|e| !e.is_empty()) {
            ask["effort"] = json!(e);
        }
        asks.push(ask);
    }
    if let Some(m) = mode.filter(|m| !m.is_empty()) {
        asks.push(json!({"type": "mode", "mode": m}));
    }
    for ask in asks {
        let reply = crate::sessions::host::client::ask(&socket, &ask.to_string())
            .filter(|r| !r.is_null())
            .ok_or_else(|| unavailable("its host does not answer"))?;
        if !crate::shared::formats::js_json::truthy(&reply["ok"]) {
            return Err(unavailable(&crate::sessions::host::client::js_string(
                &reply["error"],
            )));
        }
    }
    // Mid-turn Claude queues `/effort` behind the turn: the rest is confirmed, the effort queued.
    let queued = agent == "claude" && effort.is_some() && in_turn(&record);
    if agent != "codex" {
        let journal = crate::sessions::host::session::journal_file(call, id);
        let mut waited = 0;
        loop {
            let text = crate::sessions::host::session::read_journal(&journal).unwrap_or_default();
            let lines = crate::sessions::host::session::journal_lines(&text);
            let events: Vec<Value> = entries(lines.get(before..).unwrap_or_default())
                .into_iter()
                .filter_map(|e| match e {
                    Entry::Event(e) => Some(e),
                    Entry::Sent(_) => None,
                })
                .collect();
            match confirmed(
                &events,
                model.is_some(),
                effort.filter(|e| !e.is_empty() && !queued),
                mode.is_some(),
            ) {
                Some(Ok(())) => break,
                Some(Err(reason)) => return Err(unavailable(&reason)),
                None => {}
            }
            if waited >= CONFIRM_MS {
                return Err(unavailable("the agent did not confirm the change in 10 s"));
            }
            std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
            waited += POLL_MS;
        }
    }
    // A model of Antigravity's brings an effort of its own.
    let now = match antigravity && model.is_some() {
        true => session_controls(call, id)?,
        false => Map::new(),
    };
    let kept = effort.filter(|e| !e.is_empty());
    let kept = kept.or(now.get("effort").and_then(Value::as_str));
    let mode = mode.filter(|m| {
        antigravity || agent == "codex" && *m != "plan" && !record.contains_key("permissionMode")
    });
    if model.is_some() || kept.is_some() || mode.is_some() {
        let dir = crate::profile::context::path_of(call, "sessions");
        let written = crate::sessions::record::store::edit(Path::new(&dir), id, |r| {
            if let Some(m) = model {
                r.insert("model".into(), json!(m));
            }
            if let Some(e) = kept {
                r.insert("effort".into(), json!(e));
            } else if antigravity && model.is_some() {
                // Its new model has no levels.
                r.remove("effort");
            }
            if let Some(m) = mode {
                r.insert("agentMode".into(), json!(m));
            }
            true
        });
        written
            .ok_or_else(|| Failure::internal(format!("session {id}'s record was not written")))?;
    }
    let mut after = session_controls(call, id)?;
    if let Some(e) = effort.filter(|_| queued) {
        after.insert("effortQueued".into(), json!(e));
    }
    Ok(after)
}

/// lifecycle.ts `inTurn`: working, or waiting on a person.
pub fn in_turn(r: &Map<String, Value>) -> bool {
    let r = Value::Object(r.clone());
    r["lastState"]["state"] == "working" || crate::sessions::input::send::waiting(&r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(agent: &str) -> Map<String, Value> {
        json!({"id": "a1b2c3d4", "agent": agent, "view": "structured", "lastState": {"state": "idle"}})
            .as_object()
            .cloned()
            .unwrap()
    }

    #[test]
    fn a_model_reply_lists_its_models() {
        let text = "Current model: opus\nAvailable: sonnet, opus, haiku, or a full model ID.";
        assert_eq!(available_models(text), ["sonnet", "opus", "haiku"]);
        assert_eq!(available_models("Available: a, b."), ["a", "b"]);
        assert!(available_models("no list").is_empty());
    }

    #[test]
    fn a_mode_from_before_its_last_start_is_not_its_mode_now() {
        let init = |at: &str, mode: &str| {
            format!(
                r#"{{"at":"{at}","event":{{"type":"system","subtype":"init","permissionMode":"{mode}"}}}}"#
            )
        };
        let (old, new) = (
            init("2026-01-01T10:00:00.000Z", "auto"),
            init("2026-01-01T12:00:00.000Z", "plan"),
        );
        let mut r = record("claude");
        r.insert(
            "events".into(),
            json!([{"type": "switched", "at": "2026-01-01T11:00:00.000Z"}]),
        );
        let c = read_controls(&r, &[&old], Some("default")).unwrap();
        assert_eq!(c["mode"], "manual");
        let c = read_controls(&r, &[&old, &new], Some("default")).unwrap();
        assert_eq!(c["mode"], "plan");
    }

    #[test]
    fn claude_controls_follow_its_journal() {
        let lines = [
            r#"{"at":"t","event":{"type":"system","subtype":"init","model":"claude-opus","permissionMode":"default"}}"#,
            r#"{"at":"t","sent":{"type":"user","text":" /usage "}}"#,
            r#"{"at":"t","event":{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"5% used"}]}}}"#,
            r#"{"at":"t","event":{"type":"control_response","response":{"subtype":"success","response":{"mode":"plan"}}}}"#,
            r#"{"at":"t","event":{"type":"assistant","message":{"model":"<synthetic>","content":"Set effort level to high"}}}"#,
            "not json",
        ];
        let c = read_controls(&record("claude"), &lines, None).unwrap();
        assert_eq!(c["model"], "claude-opus");
        assert_eq!(c["mode"], "plan");
        assert_eq!(c["defaultMode"], "manual");
        assert_eq!(c["effort"], "high");
        assert_eq!(c["usage"], "5% used");
        assert!(c.get("usageReport").is_none());
        assert_eq!(c["modes"], json!(["auto", "manual", "acceptEdits", "plan"]));
        assert_eq!(
            controls_text(&c),
            "a1b2c3d4: claude-opus, effort high, mode plan"
        );
    }

    #[test]
    fn a_claude_with_no_turn_yet_shows_the_mode_it_was_launched_in() {
        let mut bot = record("claude");
        bot.insert("permissionMode".into(), json!("trust"));
        let launched = launch_mode(&json!({}), &bot);
        let c = read_controls(&bot, &[], launched.as_deref()).unwrap();
        assert_eq!(
            (&c["mode"], &c["defaultMode"]),
            (&json!("auto"), &json!("auto"))
        );
        let init = r#"{"at":"t","event":{"type":"system","subtype":"init","permissionMode":"acceptEdits"}}"#;
        let c = read_controls(&bot, &[init], launched.as_deref()).unwrap();
        assert_eq!(c["mode"], "acceptEdits");
        // A profile that says nothing leaves it to Claude's own settings (`fill_saved`).
        assert_eq!(launch_mode(&json!({}), &record("claude")), None);
        assert_eq!(launch_mode(&json!({}), &record("codex")), None);
    }

    #[test]
    fn a_claude_with_no_turn_yet_shows_its_saved_settings_where_mesa_chose_nothing() {
        let saved = json!({"model": "opus", "effortLevel": "xhigh", "permissionMode": "auto"});
        let saved = saved.as_object().unwrap();
        let (mut r, mut launched) = (record("claude"), None);
        fill_saved(&mut r, &mut launched, saved);
        let c = read_controls(&r, &[], launched.as_deref()).unwrap();
        assert_eq!(controls_text(&c), "a1b2c3d4: opus, effort xhigh, mode auto");
        let mut chosen = record("claude");
        chosen.insert("model".into(), json!("sonnet"));
        let mut launched = Some("plan".to_owned());
        fill_saved(&mut chosen, &mut launched, saved);
        assert_eq!(chosen["model"], "sonnet");
        assert_eq!(launched.as_deref(), Some("plan"));
    }

    #[test]
    fn codex_controls_read_its_thread_and_models() {
        let lines = [
            r#"{"at":"t","event":{"id":"thread/start#1","result":{"thread":{"id":"th"},"model":"gpt-5","approvalPolicy":"never","sandbox":{"type":"dangerFullAccess"}}}}"#,
            r#"{"at":"t","event":{"id":"model/list#2","result":{"data":[{"id":"gpt-5","displayName":"GPT-5","isDefault":true},{"id":"x","hidden":true}]}}}"#,
        ];
        let c = read_controls(&record("codex"), &lines, None).unwrap();
        assert_eq!(c["model"], "gpt-5");
        assert_eq!(c["mode"], "full-access");
        assert_eq!(c["models"], json!(["gpt-5"]));
        assert_eq!(c["defaultModel"], "gpt-5");
        assert_eq!(
            c["modes"],
            json!(["read-only", "auto", "full-access", "plan"])
        );
    }

    #[test]
    fn a_bots_codex_is_in_its_own_preset_again_once_it_restarts() {
        let start = r#"{"at":"t","event":{"id":"thread/resume#1","result":{"thread":{"id":"th"},"model":"gpt-5","approvalPolicy":"on-request","sandbox":{"type":"workspaceWrite"}}}}"#;
        let sent = r#"{"at":"t","sent":{"type":"mode","mode":"read-only"}}"#;
        let mut bot = record("codex");
        bot.insert("permissionMode".into(), json!("edits"));
        let mode = |r: &Map<String, Value>| {
            let c = read_controls(r, &[start, sent, start], None).unwrap();
            c["mode"].clone()
        };
        assert_eq!(mode(&bot), "auto");
        assert_eq!(mode(&record("codex")), "read-only");
    }

    #[test]
    fn a_codex_model_has_efforts_and_its_plan_limits() {
        let lines = [
            r#"{"at":"t","event":{"id":"thread/start#1","result":{"thread":{"id":"th"},"model":"gpt-9-tern","approvalPolicy":"on-request","sandbox":{"type":"readOnly"}}}}"#,
            r#"{"at":"t","event":{"id":"model/list#2","result":{"data":[{"id":"gpt-9-tern","displayName":"Tern","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"max"}]},{"id":"gpt-9-gull","displayName":"Gull","supportedReasoningEfforts":[{"reasoningEffort":"high"}]}]}}}"#,
            r#"{"at":"t","event":{"id":"account/rateLimits/read#3","result":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":70,"windowDurationMins":300,"resetsAt":1800000000},"secondary":{"usedPercent":7,"windowDurationMins":10080}}}}}"#,
            r#"{"at":"t","event":{"method":"account/rateLimits/updated","params":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":76,"windowDurationMins":300,"resetsAt":1800000000}}}}}"#,
            r#"{"at":"t","sent":{"type":"mode","mode":"plan"}}"#,
        ];
        let c = read_controls(&record("codex"), &lines, None).unwrap();
        assert_eq!(c["efforts"], json!(["low", "max"]));
        assert_eq!(c["modelEfforts"]["gpt-9-gull"], json!(["high"]));
        assert_eq!(
            (&c["mode"], &c["defaultMode"]),
            (&json!("plan"), &json!("read-only"))
        );
        assert_eq!(
            c["limits"],
            json!([
                {"label": "5-hour limit", "usedPercent": 76, "resetsAt": "2027-01-15T08:00:00.000Z"},
                {"label": "Weekly limit", "usedPercent": 7},
            ])
        );
        assert_eq!(codex_refusal(&c, None, Some("max")), None);
        assert_eq!(codex_refusal(&c, Some("gpt-9-gull"), Some("high")), None);
        let why = codex_refusal(&c, Some("gpt-9-gull"), Some("max")).unwrap();
        assert_eq!(why, "gpt-9-gull --effort is one of high, not max");
        let why = codex_refusal(&c, Some("gpt-9-heron"), None).unwrap();
        assert!(why.ends_with("it takes gpt-9-tern, gpt-9-gull"), "{why}");
    }

    #[test]
    fn a_codex_started_without_an_effort_shows_the_one_it_runs() {
        let opened = |effort: Value| {
            json!({"at": "t", "event": {"id": "thread/start#1", "result": {"thread": {"id": "th"}, "model": "gpt-9-tern", "reasoningEffort": effort}}}).to_string()
        };
        let list = r#"{"at":"t","event":{"id":"model/list#2","result":{"data":[{"id":"gpt-9-tern","defaultReasoningEffort":"low"}]}}}"#;
        let effort = |r: &Map<String, Value>, lines: &[&str]| {
            read_controls(r, lines, None)
                .unwrap()
                .get("effort")
                .cloned()
        };
        let r = record("codex");
        assert_eq!(effort(&r, &[&opened(Value::Null)]), None);
        assert_eq!(
            effort(&r, &[&opened(Value::Null), list]),
            Some(json!("low"))
        );
        assert_eq!(
            effort(&r, &[&opened(json!("high")), list]),
            Some(json!("high"))
        );
        let mut set = record("codex");
        set.insert("effort".into(), json!("max"));
        assert_eq!(
            effort(&set, &[&opened(json!("high")), list]),
            Some(json!("max"))
        );
    }

    #[test]
    fn a_terminal_session_has_no_controls() {
        let mut r = record("claude");
        r.remove("view");
        let refused = read_controls(&r, &[], None).unwrap_err();
        assert!(
            refused
                .message
                .contains("mesa sessions view a1b2c3d4 structured first")
        );
    }

    #[test]
    fn claude_confirms_or_refuses_a_change() {
        let ok = json!({"type": "control_response", "response": {"subtype": "success", "response": {"model": "opus"}}});
        assert_eq!(confirmed(&[ok], true, None, false), Some(Ok(())));
        let effort = json!({"type": "assistant", "message": {"model": "<synthetic>", "content": "Invalid effort: huge"}});
        assert_eq!(
            confirmed(&[effort], false, Some("high"), false),
            Some(Err("Invalid effort: huge".into()))
        );
        assert_eq!(confirmed(&[], false, None, true), None);
    }
}
