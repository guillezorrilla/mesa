//! `mesa discover` (sessions/native/discovery.ts `discoverNative`, the CLI's commands/discover.ts):
//! the project folders, running sessions and recent Claude Code and Codex conversations no profile
//! holds. A session record that does not read is skipped, as store.readable() skips it.

use std::path::Path;
use std::process::ExitCode;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};

/// DISCOVERY_DAYS.
const DAYS: u64 = 30;
/// How long a stopped Claude Code has to leave its listing.
const GONE_WAIT_MS: u64 = 5000;
const POLL_MS: u64 = 250;
const DAY_MS: i64 = 86_400_000;
/// How many conversations a scan lists.
const LIMIT: usize = 300;

/// `wholeNumber` in the CLI's input/flags.ts: `Ok` the number, `Err` for its usage error. The
/// digits are read trimmed, as `Number` and `.trim()` read them.
pub(crate) fn whole_number(value: &str) -> Result<u64, ()> {
    let value = crate::shared::formats::schema::js_trim(value);
    let digits = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    value
        .parse::<u64>()
        .ok()
        .filter(|n| digits && *n < (1 << 53))
        .ok_or(())
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let days = match call.values.value("days") {
        None => DAYS,
        Some(flag) => match whole_number(flag) {
            Ok(days) => days,
            Err(()) => {
                let message = format!("--days must be a whole number, not {flag}");
                return Some(usage_error(json, &message));
            }
        },
    };
    if let Err(code) = crate::profile::config::loaded(call) {
        return Some(code);
    }
    if !(1..=365).contains(&days) {
        let message = format!("days must be a whole number from 1 to 365, not {days}");
        return Some(usage_error(json, &message));
    }
    let home = crate::profile::context::home();
    let now = crate::shared::state::now_ms();
    let start = now - days as i64 * DAY_MS;
    let Some(data) = scan(call, &home, now, start, days, LIMIT) else {
        let message = "the agents' sessions or conversations could not be read";
        return Some(crate::cli::output::fail(json, "internal", message));
    };
    Some(say_data(json, &data, &text(&data, days)))
}

/// What a scan's rows show as text (the CLI's discover).
fn text(data: &Value, days: u64) -> String {
    let list = |k: &str| data[k].as_array().map(Vec::as_slice).unwrap_or_default();
    let counted = |n: u64, noun: &str| format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
    let projects: Vec<[String; 4]> = list("projects")
        .iter()
        .map(|p| {
            let live = p["live"].as_u64().unwrap_or(0);
            let running = if live > 0 {
                format!(", {live} running")
            } else {
                String::new()
            };
            [
                p["name"].as_str().unwrap_or_default().to_owned(),
                p["path"].as_str().unwrap_or_default().to_owned(),
                format!(
                    "{}{running}",
                    counted(p["conversations"].as_u64().unwrap_or(0), "conversation")
                ),
                if p["registered"] == true {
                    "(registered)".into()
                } else {
                    String::new()
                },
            ]
        })
        .collect();
    let live: Vec<[String; 4]> = list("live")
        .iter()
        .map(|s| {
            let shown = s.get("name").or(s.get("prompt")).unwrap_or(&s["id"]);
            [
                "running".to_owned(),
                shown.as_str().unwrap_or_default().to_owned(),
                s["agent"].as_str().unwrap_or_default().to_owned(),
                s["cwd"].as_str().unwrap_or_default().to_owned(),
            ]
        })
        .collect();
    let rows = |cells: &[[String; 4]]| {
        let refs: Vec<Vec<&str>> = cells
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        crate::cli::columns::columns(&refs)
    };
    let mut lines = rows(&projects);
    lines.extend(rows(&live));
    let unplaced = data["unplaced"].as_u64().unwrap_or(0);
    if unplaced > 0 {
        lines.push(format!(
            "{} in no project folder",
            counted(unplaced, "conversation")
        ));
    }
    if data["truncated"] == true {
        let shown = list("conversations").len();
        lines.push(format!("showing newest {shown} of {}", data["total"]));
    }
    lines.retain(|l| !l.is_empty());
    if lines.is_empty() {
        format!("nothing found in the last {}", counted(days, "day"))
    } else {
        lines.join("\n")
    }
}

/// One listed agent session (listAgentProcesses), those discovery reads.
pub(crate) struct Listed {
    pub agent: &'static str,
    pub id: String,
    pub cwd: String,
    status: Option<String>,
    /// Claude Code's native lifecycle: `stopped` for a background handle that ended.
    pub stopped: bool,
    /// The live process, when the listing names one (Claude Code's).
    pub pid: Option<f64>,
    /// The whole AgentProcess, keys in the listing's order, as a board look keeps and shows it.
    pub process: Value,
}

/// The running Claude Code and Codex sessions: `claude agents --json --all` (2 s; a run that fails or
/// output ListingSchema refuses lists none), then the Codex threads
/// written in the last 10 minutes. `None` when unsure.
pub(crate) fn listing(home: &str, now: i64) -> Option<Vec<Listed>> {
    let mut rows = claude_listed()?;
    rows.extend(codex_listed(home, now)?);
    Some(rows)
}

/// listCodexSessions: the interactive Codex threads whose rollout was written in the last 10
/// minutes, with no status. `None` when unsure.
pub(crate) fn codex_listed(home: &str, now: i64) -> Option<Vec<Listed>> {
    let mut rows = Vec::new();
    for row in crate::sessions::native::history::conversations_codex(home, now - 10 * 60 * 1000)? {
        let cwd = crate::sessions::native::history::plain(Some(row.cwd))??;
        let process = json!({"agent": "codex", "cwd": cwd, "agentSessionId": row.id, "startedAt": row.started_at});
        rows.push(Listed {
            agent: "codex",
            id: row.id,
            cwd,
            status: None,
            stopped: false,
            pid: None,
            process,
        });
    }
    Some(rows)
}

/// listClaudeProcesses: `claude agents --json --all` (2 s); a run that fails, or output that is
/// not a list ListingSchema takes, lists none. `None` when unsure.
pub(crate) fn claude_listed() -> Option<Vec<Listed>> {
    if !crate::shared::programs::which::on_path("claude") {
        return Some(Vec::new());
    }
    let ran = crate::shared::process::run("claude", &["agents", "--json", "--all"], 2)?;
    if !ran.ok {
        return Some(Vec::new());
    }
    match crate::shared::formats::js_json::parse(&ran.stdout)? {
        Some(Value::Array(list)) => claude_listing(&list),
        _ => Some(Vec::new()),
    }
}

/// Waits up to GONE_WAIT_MS for Claude's process of `conversation` to leave its listing: the pid of
/// one that did not. `None` when the listing does not read.
pub(crate) fn claude_gone(conversation: &str) -> Option<Option<f64>> {
    let mut waited = 0;
    loop {
        let running = claude_listed()?
            .into_iter()
            .find(|p| p.id == conversation && p.pid.is_some_and(|pid| pid > 0.0) && !p.stopped);
        if running.is_none() || waited >= GONE_WAIT_MS {
            return Some(running.and_then(|p| p.pid));
        }
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
        waited += POLL_MS;
    }
}

/// ListingSchema over `claude agents`' list: every entry valid, or none listed.
fn claude_listing(list: &[Value]) -> Option<Vec<Listed>> {
    let string = |e: &Map<String, Value>, k: &str| e.get(k).is_none_or(Value::is_string);
    let mut rows = Vec::new();
    for entry in list {
        let Some(e) = entry.as_object() else {
            return Some(Vec::new());
        };
        let pid_ok = match e.get("pid") {
            None => true,
            Some(p) => p.as_f64().is_some_and(|n| n > 0.0 && n.fract() == 0.0),
        };
        let started = e.get("startedAt").and_then(Value::as_f64);
        let valid = pid_ok
            && e.get("cwd").is_some_and(Value::is_string)
            && e.get("sessionId").is_some_and(Value::is_string)
            && started.is_some_and(|n| (0.0..=8.64e15).contains(&n))
            && ["id", "state", "status", "waitingFor"]
                .iter()
                .all(|k| string(e, k));
        if !valid {
            return Some(Vec::new());
        }
        // Mesa's own question to Claude is no session of anybody's.
        if e["cwd"].as_str().is_some_and(crate::agents::ask::is_ask) {
            continue;
        }
        let text = |k: &str| e.get(k).and_then(Value::as_str).map(str::to_owned);
        let truthy = |k: &str| text(k).filter(|s| !s.is_empty());
        let pid = e.get("pid").and_then(Value::as_f64);
        let mut process = Map::new();
        process.insert("agent".into(), json!("claude"));
        if let Some(pid) = pid {
            process.insert("pid".into(), json!(pid as i64));
        }
        process.insert("cwd".into(), json!(text("cwd")?));
        process.insert("agentSessionId".into(), json!(text("sessionId")?));
        if let Some(name) = renamed(pid, &text("sessionId")?) {
            process.insert("name".into(), json!(name));
        }
        if let Some(id) = truthy("id") {
            process.insert("backgroundId".into(), json!(id));
        }
        if let Some(state) = truthy("state") {
            process.insert("nativeState".into(), json!(state));
        }
        let started = crate::shared::state::iso(started?.trunc() as i64);
        process.insert("startedAt".into(), json!(started));
        if let Some(status) = truthy("status") {
            process.insert("status".into(), json!(status));
        }
        if let Some(waiting) = text("waitingFor") {
            process.insert("waitingFor".into(), json!(waiting));
        }
        rows.push(Listed {
            agent: "claude",
            id: text("sessionId")?,
            cwd: text("cwd")?,
            status: truthy("status"),
            stopped: text("state").as_deref() == Some("stopped"),
            pid,
            process: Value::Object(process),
        });
    }
    Some(rows)
}

/// `renamed`: the name a person gave session `id`'s live process `pid` with /rename, from its
/// state file under Claude Code's sessions folder; none for a derived name, another session's
/// file, or one that does not read.
fn renamed(pid: Option<f64>, id: &str) -> Option<String> {
    let home = crate::profile::context::home();
    let dir = crate::sessions::native::history::env_dir("CLAUDE_CONFIG_DIR", &home, ".claude")
        .join("sessions");
    let text = std::fs::read_to_string(dir.join(format!("{}.json", pid? as i64))).ok()?;
    let state: Value = serde_json::from_str(&text).ok()?;
    let name = crate::shared::formats::schema::js_trim(state["name"].as_str()?);
    (state["nameSource"] == "user" && state["sessionId"] == id && !name.is_empty())
        .then(|| name.to_owned())
}

/// discoverNative over every folder: the scan's data, or `None` for the original.
/// `limit`: how many conversations the scan lists (`LIMIT` for `mesa discover`).
pub(crate) fn scan(
    call: &Call,
    home: &str,
    now: i64,
    start: i64,
    days: u64,
    limit: usize,
) -> Option<Value> {
    let sessions = crate::profile::context::path_of(call, "sessions");
    // store.readable(): a record that does not read is skipped.
    let (records, _) = crate::sessions::record::store::scan(Path::new(&sessions))?;
    let mut held: HashSet<String> = records
        .iter()
        .filter_map(|r| r.get("agentSessionId").and_then(Value::as_str))
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    held.extend(crate::sessions::native::history::elsewhere(call)?);
    // listed: the running ones, a stopped background handle left out.
    let mut listed = listing(home, now)?;
    listed.retain(|l| !l.stopped);
    let running: HashSet<&str> = listed.iter().map(|l| l.id.as_str()).collect();
    let mut history = crate::sessions::native::history::conversations(home, Some(start))?;
    for row in &mut history {
        row.cwd = crate::sessions::native::history::plain(Some(std::mem::take(&mut row.cwd)))??;
    }
    let files: HashMap<&str, &PathBuf> = history.iter().map(|r| (r.id.as_str(), &r.file)).collect();
    let mut placed: HashMap<String, Option<String>> = HashMap::new();
    let mut folder_of = |cwd: &str| -> Option<String> {
        placed
            .entry(cwd.to_owned())
            .or_insert_with(|| crate::projects::folder::folder(home, cwd))
            .clone()
    };
    let named = |agent: &str, id: &str| -> Option<Option<String>> {
        match agent {
            "claude" => match files.get(id) {
                Some(file) => crate::sessions::native::history::claude_name(file),
                None => {
                    match crate::sessions::native::conversation_search::transcript(home, agent, id)?
                    {
                        Some(file) => crate::sessions::native::history::claude_name(&file),
                        None => Some(None),
                    }
                }
            },
            _ => crate::sessions::native::history::codex_name(
                &crate::sessions::native::history::codex_home(home).join("session_index.jsonl"),
                id,
            ),
        }
        .and_then(crate::sessions::native::history::plain)
    };
    let mut recent: Vec<&crate::sessions::native::history::Row> = history
        .iter()
        .filter(|r| !running.contains(r.id.as_str()) && !held.contains(&r.id))
        .collect();
    recent.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

    let mut live = Vec::new();
    for l in listed.iter().filter(|l| !held.contains(&l.id)) {
        let project = folder_of(&l.cwd);
        let mut row = json!({"agent": l.agent, "id": l.id, "cwd": l.cwd, "project": project});
        if let Some(name) = named(l.agent, &l.id)? {
            row["name"] = json!(name);
        }
        let file = match files.get(l.id.as_str()) {
            Some(file) => Some((*file).clone()),
            None => crate::sessions::native::conversation_search::transcript(home, l.agent, &l.id)?,
        };
        if let Some(file) = file {
            let (prompt, updated) = crate::sessions::native::history::first_prompt(&file, l.agent)?;
            if let Some(prompt) = prompt {
                row["prompt"] = json!(prompt);
            }
            if let Some(updated) = updated {
                row["updatedAt"] = json!(updated);
            }
        }
        if let Some(status) = &l.status {
            row["status"] = json!(status);
        }
        live.push(row);
    }

    let registry = crate::projects::registry::registry(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))?;
    let registered: HashSet<&str> = registry.iter().filter_map(|e| e["path"].as_str()).collect();
    let mut projects: Vec<Value> = Vec::new();
    let mut count = |at: Option<String>, key: &str| -> Option<()> {
        let Some(at) = at else { return Some(()) };
        let row = match projects.iter_mut().position(|p| p["path"] == at.as_str()) {
            Some(i) => &mut projects[i],
            None => {
                let Some(mut candidate) = crate::projects::folder::candidate(&at) else {
                    return Some(());
                };
                candidate["registered"] = json!(registered.contains(at.as_str()));
                candidate["conversations"] = json!(0);
                candidate["live"] = json!(0);
                projects.push(candidate);
                projects.last_mut()?
            }
        };
        row[key] = json!(row[key].as_u64()? + 1);
        Some(())
    };
    for row in &live {
        count(row["project"].as_str().map(str::to_owned), "live")?;
    }
    let mut unplaced = 0;
    let mut conversations = Vec::new();
    for (i, r) in recent.iter().enumerate() {
        let project = folder_of(&r.cwd);
        if project.is_none() {
            unplaced += 1;
        }
        count(project.clone(), "conversations")?;
        if i < limit {
            let mut row = json!({"agent": r.agent, "id": r.id, "cwd": r.cwd, "project": project, "updatedAt": r.updated_at});
            if let Some(name) = named(r.agent, &r.id)? {
                row["name"] = json!(name);
            }
            conversations.push(row);
        }
    }
    Some(json!({
        "since": crate::shared::state::iso(start),
        "days": days,
        "projects": projects,
        "live": live,
        "conversations": conversations,
        "total": recent.len(),
        "unplaced": unplaced,
        "truncated": recent.len() > limit,
        "unsupported": [{"agent": "antigravity", "reason": "No qualified native CLI history source"}],
    }))
}

#[cfg(test)]
mod tests {
    use super::whole_number;

    #[test]
    fn days_read_as_whole_numbers() {
        assert_eq!(whole_number("7"), Ok(7));
        assert_eq!(whole_number("007"), Ok(7));
        assert_eq!(whole_number("-1"), Err(()));
        assert_eq!(whole_number("1.5"), Err(()));
        assert_eq!(whole_number(""), Err(()));
        assert_eq!(whole_number("99999999999999999999"), Err(()));
        assert_eq!(whole_number(" 7 "), Ok(7));
    }
}
