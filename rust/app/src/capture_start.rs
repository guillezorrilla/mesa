//! vault/capture/trigger.ts `startCapture`: a turn's end starts its session's Vault capture when
//! one is due (hook_due.rs `capture_due`): claimed with at least CAPTURE_MIN_MESSAGES newer
//! messages (capture_claim.rs), then a detached vault-capture run past the guardrail as Mesa's own
//! prompt (skill_run.rs), whose end lands it (capture_land.rs). It never fails the hook: a start
//! that fails leaves the record and a failed receipt saying why.

use std::path::Path;

use serde_json::{Value, json};

use crate::args::Parsed;
use crate::dispatch::{Bound, Call};

/// CAPTURE_MIN_MESSAGES.
const MIN_MESSAGES: usize = 10;

/// `startCapture` of session `id` in the sessions folder `dir`, once its turn's end found it due.
pub fn start(call: &Call, config: &Value, dir: &Path, id: &str) {
    let Some(Ok(Some(found))) = crate::records::find(dir, id) else {
        return;
    };
    let home = std::env::var("HOME").unwrap_or_default();
    let secrets = crate::guardrail::secrets(Some(config)).unwrap_or_default();
    let Some(Ok((claimed, input))) =
        crate::capture_claim::claim(dir, &home, &secrets, &found, MIN_MESSAGES)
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
    let run = crate::skill_run::RunInput {
        skill: "vault-capture",
        project: None,
        session: Some(id),
        agent: None,
        args: &[],
        input: Some(input.text),
        code: None,
        model: None,
        flags: true,
        detached: true,
        yes: false,
        automation: None,
    };
    let started = crate::output::quietly(|| {
        crate::skill_run::run_text(&run_call, config.clone(), &run, &|_| Some(()))
    });
    match started {
        Some(Ok(data)) => {
            // A run quick enough to land first has already written its own outcome.
            let run = data["session"].clone();
            let _ = crate::records::edit(dir, id, |r| {
                if let Some(Value::Object(c)) = r.get_mut("capture")
                    && c.get("state") == Some(&json!("running"))
                    && c.get("run").is_none()
                {
                    c.insert("run".into(), run);
                    *c = crate::capture_land::ordered(c)
                        .as_object()
                        .cloned()
                        .unwrap_or_default();
                }
                true
            });
        }
        _ => {
            let (code, message) = crate::output::last_failure().unwrap_or_else(|| {
                (
                    "internal".into(),
                    "the vault-capture run did not start".into(),
                )
            });
            let profile = crate::profile::name(call).unwrap_or_default();
            let sessions = dir.to_string_lossy().into_owned();
            crate::capture_land::failed(&sessions, config, &profile, &claimed, &code, &message);
        }
    }
}
