//! What `hookEvent` (sessions/end/end-signals.ts) does after an agent's event, settled before the
//! event is written, and the record update that follows it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;
use crate::cli::output::fail;
use crate::hooks::command::{Record, config_if_any};
use crate::hooks::due::{capture_due, claims_done, queued_after};
use crate::hooks::pointer::{cwd_of, started_pointer};

/// A record update after the event is written: core's error when it fails, a held lock's as
/// lockedBy says it (its 2 s wait is shared/state.rs's).
pub(crate) fn changed(
    call: &Call,
    dir: &Path,
    id: &str,
    patch: crate::sessions::record::store::Patch,
) -> Result<(), ExitCode> {
    match crate::sessions::record::store::update(dir, id, |_| patch) {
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

/// reportsAtTurnEnd's first reads: none with reports off or no child reporting to `parent`;
/// whether reports are due now, read without writing, their prompt one this port writes.
pub(crate) fn turn_reports(
    call: &Call,
    config: &Option<Value>,
    dir: &Path,
    parent: &str,
) -> Option<Option<TurnReports>> {
    let Some(sessions) = config.as_ref().map(|c| &c["sessions"]) else {
        return Some(None);
    };
    if sessions["childReports"] != true {
        return Some(None);
    }
    let records = crate::reports::ledger::reporting_records(dir)?;
    if !crate::reports::delivery::has_children(&records, parent) {
        return Some(None);
    }
    let hold = sessions["reportHoldSeconds"].as_f64()?;
    let file = crate::profile::context::path_of(call, "reports");
    let events = crate::profile::context::path_of(call, "events");
    let (file, events) = (Path::new(&file), Path::new(&events));
    let due = crate::reports::delivery::due_dry(file, events, &records, hold, Some(parent))?;
    // Its prompt is written once claimed: one this port cannot word is the original's.
    if !due.is_empty() {
        crate::reports::prompt::prompt(&due)?;
    }
    Some(Some(TurnReports {
        parent: parent.to_owned(),
        records,
        hold,
        idle_confidence: None,
    }))
}

/// What follows the event, settled before it is written.
pub(crate) struct Plan {
    /// refreshReadings' change to the record at a turn's end.
    pub(crate) readings: crate::sessions::record::store::Patch,
    /// The words the hook's stdout gives its agent.
    pub(crate) instruction: String,
    pub(crate) pins: bool,
    /// reportsAtTurnEnd, run once the event is written: the parent, its family as it reports now,
    /// the hold, and whether the turn goes on with its reports.
    pub(crate) reports: Option<TurnReports>,
    pub(crate) messages: bool,
    /// A person's words wait for an agent whose hook can give them as its user's (Antigravity).
    pub(crate) person: bool,
    /// startCapture's session, when a Vault capture is due at this turn's end, and whether its
    /// reports are read again after it (its run is a child the reports then see).
    pub(crate) capture: Option<(String, bool)>,
    /// checkDone's session and reply, asked when no report continues the turn.
    pub(crate) done: Option<(Record, String)>,
    /// advise's session and prompt, for a UserPromptSubmit of the conversation Mesa holds.
    pub(crate) advise: Option<(Record, Option<String>, bool)>,
    /// startAfter: what was queued after a session whose agent ended.
    pub(crate) queue: Option<(
        crate::sessions::start::launch::Ctx,
        Vec<crate::sessions::start::queue::start::Due>,
    )>,
}

pub(super) fn pending_reports(call: &Call, parent: &str) -> bool {
    let file = crate::profile::context::path_of(call, "reports");
    matches!(crate::reports::ledger::read(Path::new(&file)), Some(Ok(Some(ledger)))
        if ledger["pending"].as_array().is_some_and(|pending|
            pending.iter().any(|m| m["parent"] == parent && m["uncertain"] != true)))
}

/// A parent with news to collect at a hook or on idle delivery.
pub(crate) struct TurnReports {
    pub(crate) parent: String,
    pub(crate) records: Vec<Value>,
    pub(crate) hold: f64,
    pub(crate) idle_confidence: Option<f64>,
}

/// Everything `hookEvent` does after the event, for a record as it will be (`after`); `None`
/// when part of it is the original's.
pub(crate) fn plan(
    call: &Call,
    agent: &str,
    line: &Map<String, Value>,
    after: &Option<Record>,
    dir: &Path,
    input: &str,
    home: &str,
) -> Option<Plan> {
    let event = line["event"].as_str()?;
    let parent = crate::hooks::events::parent(line);
    let mut plan = Plan {
        readings: Vec::new(),
        instruction: String::new(),
        pins: false,
        reports: None,
        messages: false,
        person: false,
        capture: None,
        done: None,
        advise: None,
        queue: None,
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
    let speaking = !call.json
        && (call.values.given("continues")
            || agent == "antigravity"
            || (event == "UserPromptSubmit" && super::file::legacy_prompt(Path::new(home), agent)));
    plan.person = agent == "antigravity"
        && owner
            .and_then(|r| r["id"].as_str())
            .is_some_and(|id| crate::sessions::input::queue::has_persons(call, id));
    let accepts = match event {
        "UserPromptSubmit" => true,
        "PreInvocation" => agent == "antigravity",
        "PostToolUse" => agent != "antigravity",
        // A question to the person waits for the person, so only their own words come after it.
        // They empty the queue, so a turn that goes on for them cannot go on forever.
        "Stop" => {
            plan.person
                || (line["payload"]["stop_hook_active"] != true && !line.contains_key("asksPerson"))
        }
        _ => false,
    };
    plan.messages = speaking
        && accepts
        && owner.is_some_and(|r| {
            r.get("switching").is_none()
                && r.get("sleeping").is_none()
                && matches!(crate::bots::home::held::paused_home(call, r), Ok(None))
        });
    // Between Stops, look up the family only for a parent with news already in the ledger.
    if plan.messages
        && event != "Stop"
        && let Some(r) = owner.filter(|r| r["view"] != "structured")
        && pending_reports(call, r["id"].as_str()?)
    {
        plan.reports = turn_reports(call, &config()?, dir, r["id"].as_str()?).flatten();
    }
    match event {
        "Stop" => {
            if parent && let Some(r) = after {
                plan.readings = crate::sessions::board::readings::changes(r)?;
            }
            if let Some(turned) = owner {
                let config = config()?;
                let events = crate::profile::context::path_of(call, "events");
                // Antigravity's hook needs no flag: none that Mesa installed before lacks it.
                let continues = speaking && line["payload"]["stop_hook_active"] != true;
                // Codex Chat gets news through its host.
                let news = plan.messages && (agent != "codex" || turned["view"] != "structured");
                if capture_due(&config, turned, Path::new(&events))? {
                    // startCapture, after the event and its readings are written.
                    crate::vault::capture::land::ready(config.as_ref()?["vault"].as_str()?)?;
                    plan.capture = Some((turned["id"].as_str()?.to_owned(), news));
                }
                // reportsAtTurnEnd, then checkDone when no report is due.
                if news {
                    plan.reports = turn_reports(call, &config, dir, turned["id"].as_str()?)?;
                }
                if continues {
                    // checkDone asks the model only of a reply that calls the work done.
                    let reply = crate::shared::formats::js_json::lossy(
                        &line["payload"]["last_assistant_message"],
                    );
                    if let Some(reply) = reply.filter(|r| claims_done(r))
                        // Its words are posted already, and a second answer would be too.
                        && turned.get("botGroup").is_none()
                        && turned.get("botPass").is_none()
                        && model(&config) != "none"
                    {
                        plan.done = Some((turned.clone(), reply));
                    }
                }
            }
        }
        "SessionEnd" => {
            let state = if parent {
                crate::hooks::events::state(agent, line)?
            } else {
                None
            };
            let quitting = after
                .as_ref()
                .is_some_and(|r| r.get("sleeping").is_some() || r.get("switching").is_some());
            let id = line["mesaSessionId"].as_str()?;
            if state.is_some() && !quitting && queued_after(dir, id)? {
                // A config that does not open starts nothing, as startQueue's failed start does.
                plan.queue = crate::profile::config::loaded(call)
                    .ok()
                    .and_then(|config| {
                        let ctx = crate::sessions::start::launch::Ctx::new(call, config)?;
                        let due = crate::sessions::start::queue::start::plan(call, &ctx, id)?;
                        Some((ctx, due))
                    });
            }
        }
        "UserPromptSubmit" => {
            if let Some(asking) = owner {
                // Antigravity's start has no words for its agent, so its first prompt brings them.
                if agent == "antigravity" {
                    let events = crate::profile::context::path_of(call, "events");
                    let id = asking["id"].as_str()?;
                    if !crate::hooks::events::has(Path::new(&events), id, "UserPromptSubmit")?
                        && let Some(cwd) = cwd_of(call, asking)?
                    {
                        plan.instruction = started_pointer(call, asking, &cwd, &config()?)?;
                    }
                }
                let prompt = match crate::shared::formats::js_json::parse_lossy(input) {
                    Some(v) => v["prompt"].as_str().map(str::to_owned),
                    None => None,
                };
                if speaking || model(&config()?) != "none" {
                    plan.advise = Some((asking.clone(), prompt, speaking));
                }
            }
        }
        "SessionStart" => {
            if let Some(started) = owner
                && let Some(cwd) = cwd_of(call, started)?
            {
                plan.instruction = started_pointer(call, started, &cwd, &config()?)?;
            }
        }
        _ => {}
    }
    plan.pins = !call.json
        && owner.is_some_and(|r| {
            r.get("task").is_some()
                && (event == "SessionStart"
                    || (event == "UserPromptSubmit"
                        && (r["pinRefresh"] == true
                            || (agent == "antigravity" && !plan.instruction.is_empty()))))
        });
    // A main-agent turn that ended on a usage limit marks the session `limited` (Claude Code says
    // so in its last message); any other turn end, or a prompt typed since, clears the mark.
    if parent && let Some(r) = after {
        let marked = r.get("limited").is_some();
        let text = |key: &str| crate::shared::formats::js_json::lossy(&line["payload"][key]);
        let ended = || match crate::usage::limits::message::claude_turn(
            text("error").as_deref(),
            text("last_assistant_message").as_deref(),
            crate::shared::state::now_ms(),
        ) {
            Some(resets) => Some(Some(crate::usage::limits::message::mark(resets))),
            None => marked.then_some(None),
        };
        // A Codex turn's mark is its Structured host's (sessions/host/session.rs).
        let change = match event {
            "Stop" | "StopFailure" if agent == "claude" => ended(),
            "UserPromptSubmit" => marked.then_some(None),
            _ => None,
        };
        if let Some(change) = change {
            plan.readings.push(("limited", change));
        }
        // A monitor check has nobody watching: a turn that failed is its result.
        if event == "StopFailure" {
            let said = text("last_assistant_message").or_else(|| text("error"));
            if let Some(failed) = crate::bots::checks::failed(call, r, said.as_deref()) {
                plan.readings.push(("checked", Some(failed)));
            }
        }
    }
    let _ = home;
    Some(plan)
}
