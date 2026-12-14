//! What `hookEvent` (sessions/end/end-signals.ts) does after an agent's event, settled before the
//! event is written, and the record update that follows it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::dispatch::Call;
use crate::hook::{Record, config_if_any, explore_on_haiku};
use crate::hook_due::{capture_due, claims_done, queued_after};
use crate::hook_pointer::pointer;
use crate::output::fail;

/// A record update after the event is written: core's error when it fails, a held lock's as
/// lockedBy says it (its 2 s wait is state.rs's).
pub(crate) fn changed(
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
    let records = crate::report_ledger::reporting_records(dir)?;
    if !crate::report_delivery::has_children(&records, parent) {
        return Some(None);
    }
    let hold = sessions["reportHoldSeconds"].as_f64()?;
    let file = crate::profile::path(call, "reports")?;
    let events = crate::profile::path(call, "events")?;
    let (file, events) = (Path::new(&file), Path::new(&events));
    let due = crate::report_delivery::due_dry(file, events, &records, hold, Some(parent))?;
    // Its prompt is written once claimed: one this port cannot word is the original's.
    if !due.is_empty() {
        crate::report_delivery::prompt(&due)?;
    }
    Some(Some(TurnReports {
        parent: parent.to_owned(),
        records,
        hold,
        continues: !due.is_empty(),
    }))
}

/// What follows the event, settled before it is written.
pub(crate) struct Plan {
    /// refreshReadings' change to the record at a turn's end.
    pub(crate) readings: crate::records::Patch,
    /// The words the hook's stdout gives its agent.
    pub(crate) instruction: String,
    /// reportsAtTurnEnd, run once the event is written: the parent, its family as it reports now,
    /// the hold, and whether the turn goes on with its reports.
    pub(crate) reports: Option<TurnReports>,
    /// startCapture's session, when a Vault capture is due at this turn's end, and whether its
    /// reports are read again after it (its run is a child the reports then see).
    pub(crate) capture: Option<(String, bool)>,
}

/// A parent's turn end with children reporting to it.
pub(crate) struct TurnReports {
    pub(crate) parent: String,
    pub(crate) records: Vec<Value>,
    pub(crate) hold: f64,
    pub(crate) continues: bool,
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
    let parent = crate::hook_events::parent(line);
    let mut plan = Plan {
        readings: Vec::new(),
        instruction: String::new(),
        reports: None,
        capture: None,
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
                plan.readings = crate::readings::changes(r)?;
            }
            if let Some(turned) = owner {
                let config = config()?;
                let events = crate::profile::path(call, "events")?;
                if capture_due(&config, turned, Path::new(&events))? {
                    // startCapture, after the event and its readings are written.
                    crate::capture_land::ready(config.as_ref()?["vault"].as_str()?)?;
                    let reports = call.values.given("continues")
                        && line["payload"]["stop_hook_active"] != true;
                    plan.capture = Some((turned["id"].as_str()?.to_owned(), reports));
                }
                let continues = call.values.given("continues");
                let active = line["payload"]["stop_hook_active"] == true;
                if continues && !active {
                    // reportsAtTurnEnd, then checkDone when no report is due.
                    plan.reports = turn_reports(call, &config, dir, turned["id"].as_str()?)?;
                    let continued = plan.reports.as_ref().is_some_and(|r| r.continues);
                    // StopContinued is logged from the payload as an object.
                    if continued && !line["payload"].is_object() {
                        return None;
                    }
                    // checkDone asks the model only of a reply that calls the work done.
                    let reply = line["payload"]["last_assistant_message"].as_str();
                    if !continued && reply.is_some_and(claims_done) && model(&config) != "none" {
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
