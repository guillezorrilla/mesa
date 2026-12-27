//! vault/capture/trigger.ts `startCapture`: a turn's end starts its session's Vault capture when
//! one is due (hooks/due.rs `capture_due`): claimed with at least CAPTURE_MIN_MESSAGES newer
//! messages (vault/capture/claim.rs), then a detached vault-capture run past the guardrail as Mesa's own
//! prompt (sessions/run/skill.rs), whose end lands it (vault/capture/land.rs). It never fails the hook: a start
//! that fails leaves the record and a failed receipt saying why.

use std::path::Path;

use serde_json::Value;

use crate::cli::args::Parsed;
use crate::cli::dispatch::{Bound, Call};

/// CAPTURE_MIN_MESSAGES.
const MIN_MESSAGES: usize = 10;

/// `startCapture` of session `id` in the sessions folder `dir`, once its turn's end found it due.
pub fn start(call: &Call, config: &Value, dir: &Path, id: &str) {
    let Some(Ok(Some(found))) = crate::sessions::record::store::find(dir, id) else {
        return;
    };
    let home = std::env::var("HOME").unwrap_or_default();
    let secrets = crate::decisions::guardrail::secrets(Some(config)).unwrap_or_default();
    let Some(Ok((claimed, input))) =
        crate::vault::capture::claim::claim(dir, &home, &secrets, &found, MIN_MESSAGES)
    else {
        return;
    };
    let run_call = Call {
        name: "run".into(),
        args: vec![
            ("skill".into(), Bound::One("vault-capture".into())),
            ("args".into(), Bound::Rest(Vec::new())),
        ],
        values: Parsed::of(vec![("session".into(), Some(id.into()))]),
        json: call.json,
    };
    let run = crate::sessions::run::skill::RunInput {
        skill: "vault-capture",
        project: None,
        session: Some(id),
        agent: found["agent"].as_str(),
        args: &[],
        input: Some(input.text),
        code: None,
        model: None,
        flags: true,
        detached: true,
        yes: false,
        automation: None,
    };
    let started = crate::cli::output::quietly(|| {
        crate::sessions::run::skill::run_text(&run_call, config.clone(), &run, &|_| Some(()))
    });
    match started {
        Some(Ok(data)) => {
            if let Some(run) = data["session"].as_str() {
                super::claim::bind(dir, &claimed, run);
            }
        }
        _ => {
            let (code, message) = crate::cli::output::last_failure().unwrap_or_else(|| {
                (
                    "internal".into(),
                    "the vault-capture run did not start".into(),
                )
            });
            let profile = crate::profile::context::name(call).unwrap_or_default();
            let sessions = dir.to_string_lossy().into_owned();
            crate::vault::capture::land::failed(
                &sessions, config, &profile, &claimed, &code, &message,
            );
        }
    }
}
