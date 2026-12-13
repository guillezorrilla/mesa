//! `mesa hook`: what an agent's hooks run, Claude Code's on every tool use (commands/hook.ts over
//! sessions/end/end-signals.ts `hookEvent` and `tmuxEvent`, sessions/signals/hook-events.ts
//! `recordHookEvent`, and logs/ask-guard.ts). Every case is settled before its event is written:
//! one this port does not finish (a Vault capture or child reports due at a turn's end, a Decision
//! model to ask, a queued session to start, readings from a transcript) goes to the original with
//! the same stdin, so the event is written once.

use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};
use crate::records::GENERAL_PROJECT;

/// A session record, as a value: a field it lacks reads as null.
type Record = Value;

pub fn run(call: &Call, argv: &[OsString]) -> ExitCode {
    // When the hook fired: an event's `at` (processStartedAt).
    let fired = crate::state::now_iso();
    if call.name == "hook tmux" {
        return crate::pane_died::answer(call).unwrap_or_else(|| crate::original::run(argv));
    }
    let Some(input) = crate::piped::read_stdin() else {
        return crate::original::run(argv);
    };
    let text = String::from_utf8_lossy(&input);
    let answered = match call.name.as_str() {
        "hook ask-guard" => ask_guard(call, &text),
        "hook" => agent_hook(call, &text, &fired),
        _ => None,
    };
    answered.unwrap_or_else(|| crate::original::run_with_stdin(argv, &input))
}

/// `hook ask-guard`: one read-only Cloud Logs read, or a usage error (exit 2, a block).
fn ask_guard(call: &Call, payload: &str) -> Option<ExitCode> {
    // hookCommand: the Bash command a PreToolUse payload carries; empty when it carries none.
    let command = match crate::js_json::parse(payload)? {
        Some(v) => v["tool_input"]["command"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        None => String::new(),
    };
    Some(if allowed(&command) {
        say_data(call.json, &json!({"allowed": true}), "")
    } else {
        usage_error(
            call.json,
            "an Ask may run only one mesa logs gcp, errors or counts read, with nothing chained, substituted or redirected",
        )
    })
}

/// `askCommandAllowed`: it starts with a Cloud Logs read, and has no unquoted separator,
/// redirection, substitution or escape, and no substitution in double quotes.
fn allowed(command: &str) -> bool {
    let text = crate::schema::js_trim(command);
    let reads = ["mesa logs gcp", "mesa logs errors", "mesa logs counts"];
    if !reads
        .iter()
        .any(|r| text == *r || text.starts_with(&format!("{r} ")))
    {
        return false;
    }
    let mut quote = None;
    for c in text.chars() {
        match quote {
            Some('\'') => {
                if c == '\'' {
                    quote = None;
                }
            }
            Some(_) => {
                if c == '"' {
                    quote = None;
                } else if matches!(c, '`' | '$' | '\\') {
                    return false;
                }
            }
            None if c == '\'' || c == '"' => quote = Some(c),
            None => {
                if matches!(
                    c,
                    ';' | '&' | '|' | '<' | '>' | '`' | '$' | '(' | ')' | '\n' | '\r' | '\\'
                ) {
                    return false;
                }
            }
        }
    }
    quote.is_none()
}

/// What the hook prints: whether it recorded an event, and the words its agent gets.
fn said(call: &Call, event: Option<&str>, instruction: &str) -> ExitCode {
    let data = json!({"recorded": event.is_some(), "event": event});
    say_data(call.json, &data, instruction)
}

/// The profile's config as `configIfAny` reads it: `Some(None)` with none, `None` when unsure.
fn config_if_any(call: &Call) -> Option<Option<Value>> {
    crate::config::load(Path::new(&crate::profile::path(call, "config")?))
}

/// `mesa hook <agent>`: `hookEvent`, the event logged and what follows from it.
fn agent_hook(call: &Call, input: &str, fired: &str) -> Option<ExitCode> {
    let agent = call.one("agent")?;
    if agent == "antigravity" {
        return crate::antigravity_hook::answer(call, input);
    }
    if agent != "claude" && agent != "codex" {
        return Some(fail(
            call.json,
            "agent_unavailable",
            &format!("no hooks for agent {agent}"),
        ));
    }
    let Some(mut id) = crate::profile::window_id().filter(|id| crate::profile::is_session_id(id))
    else {
        return Some(said(call, None, ""));
    };
    // A payload that is not JSON still marks that the hook fired.
    let payload = match crate::js_json::parse(input)? {
        Some(v @ (Value::Object(_) | Value::Array(_))) => v,
        _ => Value::Object(Map::new()),
    };
    let agent_session = payload["session_id"].as_str().map(str::to_owned);
    let mut event = payload["hook_event_name"]
        .as_str()
        .unwrap_or("unknown")
        .to_owned();
    let dir = crate::profile::path(call, "sessions")?;
    let dir = Path::new(&dir);
    // findRecord: one that does not read is none to core, which then fails on it later.
    let mut record = match crate::records::find(dir, &id)? {
        Ok(found) => found.map(Value::Object),
        Err(()) => return None,
    };
    let setup = (event == "SetupFailed" || event == "SetupDone")
        && record.as_ref().is_some_and(|r| r["agent"] == "terminal");
    if record.as_ref().is_some_and(|r| r["agent"] != agent) && !setup {
        return Some(said(call, None, ""));
    }
    // agentSessionHolder over store.list(), which a record that does not read fails.
    let holder = |eligible: &dyn Fn(&Record) -> bool| -> Option<Option<Record>> {
        let (records, unreadable) = crate::records::scan(dir)?;
        if unreadable > 0 {
            return None;
        }
        let asid = agent_session.as_deref();
        Some(
            records
                .into_iter()
                .map(Value::Object)
                .rfind(|r| r["agentSessionId"].as_str() == asid && eligible(r)),
        )
    };
    let live = |r: &Record, a: &str| r["agent"] == a && r.get("endedAt").is_none();
    let ended = record.as_ref().is_some_and(|r| r.get("endedAt").is_some());
    if agent == "claude"
        && ended
        && agent_session.is_some()
        && let Some(found) = holder(&|r| live(r, "claude"))?
    {
        id = found["id"].as_str()?.to_owned();
        record = Some(found);
    }
    let mut identity = None;
    if agent == "codex" {
        let Some(current) = record.take().filter(|r| live(r, "codex")) else {
            return Some(said(call, None, ""));
        };
        let Some(asid) = agent_session.as_deref() else {
            return Some(said(call, None, ""));
        };
        let held = current["agentSessionId"].as_str().filter(|s| !s.is_empty());
        let chosen = match holder(&|r| live(r, "codex"))? {
            Some(matching) => matching,
            None if held.is_some() || !["SessionStart", "SessionEnd"].contains(&event.as_str()) => {
                if event != "SessionStart" || held.is_none() || held == Some(asid) {
                    return Some(said(call, None, ""));
                }
                identity = Some(if payload["source"] == "clear" {
                    "SessionIdentityChanged"
                } else {
                    "SessionIdentityAmbiguous"
                });
                current
            }
            None => current,
        };
        id = chosen["id"].as_str()?.to_owned();
        record = Some(chosen);
    }
    // secretsOrRefuse: a config that does not read refuses the event.
    let config_file = crate::profile::path(call, "config")?;
    let secrets = if Path::new(&config_file).exists() {
        match crate::config::open(call)? {
            Ok(config) => crate::config::secrets(&config),
            Err(code) => return Some(code),
        }
    } else {
        Vec::new()
    };
    if let Some(name) = identity {
        event = name.to_owned();
    }
    let home = std::env::var("HOME").ok()?;
    let mut line = Map::new();
    line.insert("at".into(), json!(fired));
    line.insert("agent".into(), json!(agent));
    line.insert("event".into(), json!(event));
    line.insert("mesaSessionId".into(), json!(id));
    if let Some(asid) = &agent_session {
        line.insert("agentSessionId".into(), json!(asid));
    }
    line.insert(
        "payload".into(),
        crate::redact::payload(&payload, &home, &secrets, Some(200)),
    );
    let held = record
        .as_ref()
        .and_then(|r| r["agentSessionId"].as_str())
        .filter(|s| !s.is_empty());
    let cleared = agent == "claude" && event == "SessionStart" && payload["source"] == "clear";
    let moved = held.is_some() && agent_session.as_deref() != held;
    if agent_session.is_some() && moved && !cleared && identity.is_none() {
        return Some(said(call, None, ""));
    }
    // The record follows its agent session id: its first, or the one a /clear moved it to.
    let follows = record.is_some()
        && agent_session.is_some()
        && agent_session.as_deref() != record.as_ref().and_then(|r| r["agentSessionId"].as_str())
        && identity.is_none()
        && (agent == "claude" || event == "SessionStart");
    let mut after = record.clone();
    if follows && let Some(Value::Object(r)) = after.as_mut() {
        r.insert("agentSessionId".into(), json!(agent_session));
    }
    let plan = plan(call, agent, &line, &after, dir, input, &home)?;
    // Written now: nothing below goes to the original.
    let events = crate::profile::path(call, "events")?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&events)
        .ok()?;
    let log = Path::new(&events).join(format!("{id}.jsonl"));
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .ok()?;
    file.write_all(format!("{}\n", crate::redact::json(&Value::Object(line))).as_bytes())
        .ok()?;
    if follows {
        let asid = json!(agent_session);
        if let Err(code) = changed(call, dir, &id, vec![("agentSessionId", Some(asid))]) {
            return Some(code);
        }
    }
    if !plan.readings.is_empty()
        && let Err(code) = changed(call, dir, &id, plan.readings)
    {
        return Some(code);
    }
    Some(said(call, Some(&event), &plan.instruction))
}

/// A record update after the event is written: core's error when it fails, a held lock's as
/// lockedBy says it (its 2 s wait is state.rs's).
fn changed(
    call: &Call,
    dir: &Path,
    id: &str,
    patch: crate::records::Patch,
) -> Result<(), ExitCode> {
    match crate::records::update(dir, id, |_| patch) {
        Some(Ok(_)) => Ok(()),
        Some(Err(message)) => Err(fail(call.json, "not_found", &message)),
        None => {
            let lock = dir.join(format!("{id}.json.lock"));
            let message = format!(
                "session {id} is locked by another mesa process ({}); retry, or delete that file if no mesa is running",
                lock.display()
            );
            Err(fail(call.json, "locked", &message))
        }
    }
}

/// What follows the event, settled before it is written.
struct Plan {
    /// refreshReadings' change to the record at a turn's end.
    readings: crate::records::Patch,
    /// The words the hook's stdout gives its agent.
    instruction: String,
}

/// Everything `hookEvent` does after the event, for a record as it will be (`after`); `None`
/// when part of it is the original's.
fn plan(
    call: &Call,
    agent: &str,
    line: &Map<String, Value>,
    after: &Option<Record>,
    dir: &Path,
    input: &str,
    home: &str,
) -> Option<Plan> {
    let event = line["event"].as_str()?;
    let parent = crate::hook_events::parent(line);
    let mut plan = Plan {
        readings: Vec::new(),
        instruction: String::new(),
    };
    // owner: the live record whose own native conversation sent the event.
    let owner = after.as_ref().filter(|r| {
        parent
            && r["agent"] == agent
            && r.get("endedAt").is_none()
            && line
                .get("agentSessionId")
                .and_then(Value::as_str)
                .is_some_and(|a| !a.is_empty() && r["agentSessionId"] == a)
    });
    let config = || config_if_any(call);
    let model = |config: &Option<Value>| {
        config
            .as_ref()
            .and_then(|c| c["decisions"]["model"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "none".into())
    };
    match event {
        "Stop" => {
            if parent && let Some(r) = after {
                plan.readings = readings(r)?;
            }
            if let Some(turned) = owner {
                let config = config()?;
                let events = crate::profile::path(call, "events")?;
                if capture_due(&config, turned, Path::new(&events))? {
                    return None;
                }
                let continues = call.values.given("continues");
                let active = line["payload"]["stop_hook_active"] == true;
                if continues && !active {
                    // reportsAtTurnEnd, then checkDone: either asks what this port does not.
                    let reports = config
                        .as_ref()
                        .is_some_and(|c| c["sessions"]["childReports"] == true);
                    if reports && reports_pending(dir, turned["id"].as_str()?)? {
                        return None;
                    }
                    let reply = line["payload"]["last_assistant_message"].is_string();
                    if reply && model(&config) != "none" {
                        return None;
                    }
                }
            }
        }
        "SessionEnd" => {
            let state = if parent {
                crate::hook_events::state(agent, line)?
            } else {
                None
            };
            let quitting = after
                .as_ref()
                .is_some_and(|r| r.get("sleeping").is_some() || r.get("switching").is_some());
            if state.is_some() && !quitting && queued_after(dir, line["mesaSessionId"].as_str()?)? {
                return None;
            }
        }
        "PreToolUse" if agent == "claude" => {
            plan.instruction = explore_on_haiku(input).unwrap_or_default();
        }
        "UserPromptSubmit" => {
            if let Some(asking) = owner {
                let prompt = match crate::js_json::parse(input)? {
                    Some(v) => v["prompt"].as_str().map(str::to_owned),
                    None => None,
                };
                let asked =
                    |s: Option<&str>| s.is_some_and(|s| !crate::schema::js_trim(s).is_empty());
                let config = config()?;
                if (asked(prompt.as_deref()) || asked(asking["goal"].as_str()))
                    && model(&config) != "none"
                {
                    return None;
                }
            }
        }
        "SessionStart" => {
            if let Some(started) = owner {
                let folder = started["cwd"]
                    .as_str()
                    .or_else(|| started["worktree"]["path"].as_str())
                    .map(str::to_owned);
                let cwd = match folder {
                    Some(cwd) => Some(cwd),
                    None => {
                        let registry = crate::profile::path(call, "registry")?;
                        crate::projects::registry(Path::new(&registry))?
                            .iter()
                            .find(|e| e["name"] == started["project"])
                            .and_then(|e| e["path"].as_str().map(str::to_owned))
                    }
                };
                if let Some(cwd) = cwd {
                    let config = config()?;
                    // decisionsReach: the decision command is configured while a model is and the
                    // person has not turned it off, which a session's decisions file says.
                    let decisions = if model(&config) == "none" {
                        false
                    } else {
                        let file = crate::profile::path(call, "decisions")?;
                        let file =
                            Path::new(&file).join(format!("{}.json", started["id"].as_str()?));
                        if file.exists() {
                            return None;
                        }
                        true
                    };
                    let guidelines = config
                        .as_ref()
                        .is_some_and(|c| c["sessions"]["guidelines"] == true);
                    let profile = crate::profile::name(call)?;
                    plan.instruction = pointer(started, &profile, &cwd, decisions, guidelines);
                }
            }
        }
        _ => {}
    }
    let _ = home;
    Some(plan)
}

/// refreshReadings' change, as it reads the session's agent: none for a terminal or a session not
/// yet named, and with no transcript on this machine no context use. `None` when a transcript is
/// there to read, for the original.
fn readings(r: &Record) -> Option<crate::records::Patch> {
    let agent = r["agent"].as_str()?;
    let Some(asid) = r["agentSessionId"].as_str().filter(|s| !s.is_empty()) else {
        return Some(Vec::new());
    };
    if agent == "terminal" || agent == "antigravity" {
        return Some(Vec::new());
    }
    if crate::usage_readers::transcript(agent, asid)?.is_some() {
        return None;
    }
    Some(if r.get("context").is_some() {
        vec![("context", None)]
    } else {
        Vec::new()
    })
}

/// vault/capture/trigger.ts `due`: capture on with a laid-out vault, an interactive Claude Code or
/// Codex session on a project, last captured (else started) at least 20 minutes ago, with a
/// conversation (`hasConversation`). One whose agent's transcript is on this machine may start a
/// capture run, which is the original's; with none, claimCapture refuses it and nothing is written.
fn capture_due(config: &Option<Value>, s: &Record, events: &Path) -> Option<bool> {
    let Some(config) = config else {
        return Some(false);
    };
    if config["vaultCapture"] != true {
        return Some(false);
    }
    let vault = config["vault"].as_str()?;
    if !Path::new(vault).join("log.md").exists() {
        return Some(false);
    }
    if s["kind"] != "interactive" || s["project"] == GENERAL_PROJECT {
        return Some(false);
    }
    if s["agent"] != "claude" && s["agent"] != "codex" {
        return Some(false);
    }
    let since = s["capture"]["at"].as_str().or(s["startedAt"].as_str())?;
    let since = crate::schema::iso_ms(since)?;
    if crate::state::now_ms() - since < 20 * 60 * 1000 {
        return Some(false);
    }
    let goal = s["goal"]
        .as_str()
        .is_some_and(|g| !crate::schema::js_trim(g).is_empty());
    let sent = s["events"]
        .as_array()
        .is_some_and(|e| e.iter().any(|e| e["type"] == "send"));
    let prompted = || -> Option<bool> {
        let logged = crate::hook_events::read(events, s["id"].as_str()?)?;
        Some(logged.iter().any(|e| e["event"] == "UserPromptSubmit"))
    };
    if !goal && !sent && !prompted()? {
        return Some(false);
    }
    let Some(asid) = s["agentSessionId"].as_str().filter(|a| !a.is_empty()) else {
        return Some(false);
    };
    Some(crate::usage_readers::transcript(s["agent"].as_str()?, asid)?.is_some())
}

/// Whether `parent` has children reporting to it now (reportingRecords): its reports are the
/// original's to collect.
fn reports_pending(dir: &Path, parent: &str) -> Option<bool> {
    let records: Vec<Value> = crate::records::readable(dir)?
        .into_iter()
        .map(Value::Object)
        .collect();
    Some(
        crate::board_look::parents_now(&records)
            .iter()
            .any(|(_, now)| now.as_deref() == Some(parent)),
    )
}

/// dueToStart over store.list(): a queued session waiting on `id`, unclaimed or its claim 30 s
/// old, which startQueued starts (the original's); a record that does not read fails the list.
fn queued_after(dir: &Path, id: &str) -> Option<bool> {
    let (records, unreadable) = crate::records::scan(dir)?;
    if unreadable > 0 {
        return None;
    }
    let now = crate::state::now_ms();
    for r in records.into_iter().map(Value::Object) {
        let startable = r["lastState"]["state"] == "queued"
            && r.get("pending").is_some()
            && match r["pending"]["claimedAt"].as_str() {
                None => true,
                Some(at) => now - crate::schema::iso_ms(at)? >= 30_000,
            };
        if r["after"] == id && startable {
            return Some(true);
        }
    }
    Some(false)
}

/// agents/claude/explore-model.ts `exploreOnHaiku`: an Explore subagent with no model runs on Haiku.
fn explore_on_haiku(payload: &str) -> Option<String> {
    let call = crate::js_json::parse(payload)??;
    let input = call.get("tool_input")?.as_object()?;
    let falsy = |v: &Value| match v {
        Value::Null | Value::Bool(false) => true,
        Value::String(s) => s.is_empty(),
        Value::Number(n) => n.as_f64() == Some(0.0),
        _ => false,
    };
    if call["tool_name"] != "Agent"
        || input.get("subagent_type") != Some(&json!("Explore"))
        || input.get("model").is_some_and(|m| !falsy(m))
    {
        return None;
    }
    let mut updated = crate::js_json::object_order(input.clone());
    updated.insert("model".into(), json!("haiku"));
    let out =
        json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "updatedInput": updated}});
    Some(crate::js_json::compact(&out))
}

const EXPLORE_LINE: &str =
    "Many-file questions: ask an Explore agent with model haiku; keep its answer, not the files.";
const GUIDELINES_LINE: &str = "Guidelines: before live tests, config writes outside the repo, or asking the person for access or a decision, read the agent-guidelines skill.";
const DECISIONS_LINE: &str = "Decisions: mesa decisions evaluate --json, the request on stdin (the mesa skill), gives advice only. Before presenting options with a recommendation, ask next-step and show its probabilities beside it and in mesa vault save decision; preference questions are the person's. Before claiming a task done, ask evidence. Prompts may carry Mesa advice; weigh it, it never acts.";

/// sessions/native/instructions.ts `mesaPointer`: the session, how to reach Mesa and the vault,
/// then its capability lines.
pub fn pointer(r: &Record, profile: &str, cwd: &str, decisions: bool, guidelines: bool) -> String {
    let id = r["id"].as_str().unwrap_or_default();
    let project = r["project"].as_str().unwrap_or_default();
    let general = project == GENERAL_PROJECT;
    let prefix = if r["agent"] == "codex" { "$" } else { "/" };
    let skills = if general {
        "mesa skills list --json".to_owned()
    } else {
        format!("mesa skills list {project} --json")
    };
    let vault = if general {
        "mesa vault context --general --json".to_owned()
    } else {
        format!("mesa vault context {project} --json")
    };
    let setup = r["setupSession"]
        .as_str()
        .map(|s| format!("; setup in session {s}"))
        .unwrap_or_default();
    let mut lines = vec![
        format!(
            "Mesa session {id}{setup}; profile {profile}; project {project}; cwd {}.",
            crate::js_json::compact(&json!(cwd))
        ),
        format!("Your saved goal is in the startup prompt; keep it. Record: mesa show {id} --json."),
        format!("Help: mesa help --agent. Skills: {skills}, invoked here as {prefix}skill-name."),
        "Coordinate: mesa sessions --json, mesa open [--after], send, handoff; check state before sending. Only a human answers permission or question prompts.".to_owned(),
        "Guardrails check sent prompts; never bypass a block without the user.".to_owned(),
        format!("Vault (the mesa-vault skill): when past work bears on it, {vault}; mesa vault search <words> --json, read <path>, goals. After a design decision or a correction: search, then mesa vault save decision; save summary, save note only for lasting knowledge."),
    ];
    if let Some(additional) = r["additional"].as_array() {
        let used = lines.join("\n").len();
        lines.insert(1, also_in(additional, used));
    }
    if r["agent"] == "claude" {
        lines.push(EXPLORE_LINE.to_owned());
    }
    if guidelines {
        lines.push(GUIDELINES_LINE.to_owned());
    }
    if decisions {
        lines.push(DECISIONS_LINE.to_owned());
    }
    lines.join("\n")
}

/// `alsoIn`: as many additional projects as fit under the pointer's 1,000 bytes, then `and N more`.
fn also_in(additional: &[Value], used: usize) -> String {
    let names: Vec<&str> = additional
        .iter()
        .filter_map(|a| a["project"].as_str())
        .collect();
    let line = |shown: &[&str]| {
        let more = names.len() - shown.len();
        let mut all: Vec<String> = shown.iter().map(|s| (*s).to_owned()).collect();
        if more > 0 {
            all.push(format!("and {more} more"));
        }
        format!("Also in projects {}.", all.join(", "))
    };
    let mut shown = names.as_slice();
    while !shown.is_empty() && used + 1 + line(shown).len() >= 1000 {
        shown = &shown[..shown.len() - 1];
    }
    line(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_guard_lets_through_one_read() {
        assert!(allowed("  mesa logs gcp --since 1h 'a;b'"));
        assert!(allowed("mesa logs errors"));
        assert!(!allowed("mesa logs gcpx"));
        assert!(!allowed("mesa logs gcp; rm -rf x"));
        assert!(!allowed("mesa logs gcp \"$(x)\""));
        assert!(!allowed("mesa logs gcp 'open"));
    }

    #[test]
    fn explore_runs_on_haiku() {
        let out = explore_on_haiku(
            r#"{"tool_name":"Agent","tool_input":{"subagent_type":"Explore","model":""}}"#,
        );
        assert_eq!(
            out.as_deref(),
            Some(
                r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","updatedInput":{"subagent_type":"Explore","model":"haiku"}}}"#
            )
        );
        assert!(
            explore_on_haiku(
                r#"{"tool_name":"Agent","tool_input":{"subagent_type":"Explore","model":"opus"}}"#
            )
            .is_none()
        );
    }
}
