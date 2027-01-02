//! Claude Code's asyncRewake hooks run in the owning Terminal. Exit 2 with the
//! queued words starts a turn even when no other hook would fire.
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::hooks::signals;
use crate::reports::{delivery, ledger};
use crate::sessions::input::{queue, send};
use crate::sessions::start::launch::{Ctx, words};
use serde_json::{Value, json};

pub(crate) fn signal(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.wake"))
}

pub(crate) fn notify(dir: &Path, id: &str) {
    let _ = crate::shared::state::write_atomic(
        &signal(dir, id),
        crate::shared::state::now_iso().as_bytes(),
        0o600,
    );
}

pub(crate) fn install(ctx: &Ctx, id: &str, hooks: &mut Value) {
    let path = signal(Path::new(&ctx.sessions), id);
    let watch = |event: &str| {
        let watch = json!({"hookSpecificOutput":{"hookEventName":event,"watchPaths":[path]}});
        let print = format!(
            "printf '%s' {}",
            crate::shared::process::shell_word(&watch.to_string())
        );
        json!({"type":"command","command":print})
    };
    let command = format!("{} hook claude --continues 2>/dev/null", words(&ctx.me));
    let wake = json!({"type":"command","command":command,"asyncRewake":true});
    // Also check at startup for a send that arrived before the watcher.
    hooks["SessionStart"] = json!([{"hooks":[watch("SessionStart"),wake]}]);
    // Claude Code drops the watch when a command changes folder, even one it resets.
    hooks["CwdChanged"] = json!([{"hooks":[watch("CwdChanged")]}]);
    hooks["FileChanged"] = json!([{"hooks":[wake]}]);
}

pub(crate) fn eligible(call: &Call, r: &Value) -> bool {
    !send::waiting(r) && takes(call, r)
}

/// Whether the mod may submit words in `r`'s Terminal. Behind an open dialog they wait, and answer nothing.
pub(crate) fn takes(call: &Call, r: &Value) -> bool {
    r["agent"] == "claude"
        && r["kind"] == "interactive"
        && r["view"] != "structured"
        && r["agentSessionId"].as_str().is_some_and(|s| !s.is_empty())
        && ["endedAt", "sleeping", "switching", "backgroundId"]
            .iter()
            .all(|k| r.get(*k).is_none())
        && matches!(crate::bots::home::held::paused_home(call, r), Ok(None))
}

pub(super) fn deliver(
    call: &Call,
    dir: &Path,
    id: &str,
    record: Option<&Value>,
    payload: &Value,
    mut out: impl std::io::Write,
) -> ExitCode {
    let Some(r) = record else {
        return ExitCode::SUCCESS;
    };
    if call.json
        || !eligible(call, r)
        || payload.get("agent_id").is_some()
        || payload["session_id"] != r["agentSessionId"]
    {
        return ExitCode::SUCCESS;
    }
    let path = signal(dir, id);
    if !path.exists()
        || (payload["hook_event_name"] == "FileChanged" && payload["file_path"] != json!(path))
    {
        return ExitCode::SUCCESS;
    }
    let events = crate::profile::context::path_of(call, "events");
    let asked = || crate::reports::delivery::asked(Path::new(&events), id).is_some();
    // Nobody waits for this hook, so the mod has its time first. The session may go on meanwhile.
    let waits = || {
        let whose = if asked() {
            queue::Whose::Person
        } else {
            queue::Whose::Any
        };
        queue::settling(call, id, whose)
    };
    while waits() {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let now = send::find(dir, id).flatten();
    let Some(r) = now
        .as_ref()
        .filter(|r| eligible(call, r) && payload["session_id"] == r["agentSessionId"])
    else {
        return ExitCode::SUCCESS;
    };
    let mut code = ExitCode::SUCCESS;
    let person_only = asked();
    let mut write = |text: &str| {
        let ok = out
            .write_all(text.as_bytes())
            .and_then(|_| out.flush())
            .is_ok();
        code = if ok {
            ExitCode::from(2)
        } else {
            ExitCode::FAILURE
        };
        ok
    };
    let whose = if person_only {
        queue::Whose::Person
    } else {
        queue::Whose::Any
    };
    let empty = queue::deliver(call, id, queue::CONTEXT_CHARS, whose, false, |text, _| {
        write(text)
    });
    if empty
        && !person_only
        && let Some(turn) = idle_reports(call, dir, id, r, Path::new(&events))
    {
        use crate::sessions::input::handoff::Outcome;
        delivery::handoff(call, dir, &turn, "Claude wake hook", |text, _| {
            if write(text) {
                Outcome::Accepted
            } else {
                Outcome::Retry
            }
        });
    }
    code
}

fn idle_reports(
    call: &Call,
    dir: &Path,
    id: &str,
    r: &Value,
    events: &Path,
) -> Option<super::plan::TurnReports> {
    let config = crate::profile::config::opened(call).ok()?;
    if config["sessions"]["childReports"] != true {
        return None;
    }
    let confidence = delivery::idle_confidence(r, config["decisions"]["threshold"].as_f64()?)?;
    // A resolved gate can be the only news, even before the first worker starts.
    if !super::plan::pending_reports(call, id) {
        return None;
    }
    let records = ledger::reporting_records(dir)?;
    // The board may still say idle after the next prompt or permission request.
    let log = signals::read(events, id)?;
    if let Some(latest) = signals::state_event("claude", &log)?
        && (signals::hook_state("claude", latest)? != Some("idle")
            || latest["asksPerson"] == true
            || latest["agentSessionId"] != r["agentSessionId"])
    {
        return None;
    }
    Some(super::plan::TurnReports {
        parent: id.to_owned(),
        records,
        hold: config["sessions"]["reportHoldSeconds"].as_f64()?,
        idle_confidence: Some(confidence),
    })
}
