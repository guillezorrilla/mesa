//! Claude Code's asyncRewake hooks run in the owning Terminal. Exit 2 with the
//! queued words starts a turn even when no other hook would fire.
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::cli::dispatch::Call;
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
    let watch = json!({"hookSpecificOutput":{"hookEventName":"SessionStart","watchPaths":[path]}});
    let setup = format!(
        "printf '%s' {}",
        crate::shared::process::shell_word(&watch.to_string())
    );
    let command = format!("{} hook claude --continues 2>/dev/null", words(&ctx.me));
    let wake = json!({"type":"command","command":command,"asyncRewake":true});
    // Also check at startup for a send that arrived before the watcher.
    hooks["SessionStart"] = json!([{"hooks":[{"type":"command","command":setup},wake]}]);
    hooks["FileChanged"] = json!([{"hooks":[wake]}]);
}

pub(crate) fn eligible(call: &Call, r: &Value) -> bool {
    r["agent"] == "claude"
        && r["kind"] == "interactive"
        && r["view"] != "structured"
        && !send::waiting(r)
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
    let code = std::cell::Cell::new(ExitCode::SUCCESS);
    let events = crate::profile::context::path_of(call, "events");
    let person_only = crate::reports::delivery::asked(Path::new(&events), id).is_some();
    let mut write = |text: &str| {
        let ok = out
            .write_all(text.as_bytes())
            .and_then(|_| out.flush())
            .is_ok();
        code.set(if ok {
            ExitCode::from(2)
        } else {
            ExitCode::FAILURE
        });
        ok
    };
    queue::deliver(call, id, queue::CONTEXT_CHARS, person_only, &mut write);
    if code.get() != ExitCode::SUCCESS || person_only || r["lastState"]["state"] != "idle" {
        return code.get();
    }
    if let Ok(config) = crate::profile::config::opened(call)
        && let Some(threshold) = config["decisions"]["threshold"].as_f64()
        && r["lastState"]["confidence"]
            .as_f64()
            .is_some_and(|c| c >= threshold)
        && let Some(Some(turn)) = super::plan::turn_reports(call, &Some(config), dir, id)
    {
        use crate::sessions::input::handoff::Outcome;
        crate::reports::delivery::handoff(call, dir, &turn, "Claude wake hook", |text, _| {
            if write(text) {
                Outcome::Accepted
            } else {
                Outcome::Retry
            }
        });
    }
    code.get()
}
