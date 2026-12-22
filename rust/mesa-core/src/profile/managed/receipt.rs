//! The Receipt of a start the Managed config refused: `mesa receipts --kind guardrail` shows what was
//! asked for and which agent it was.

use std::cell::RefCell;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::last_failure;
use crate::receipts::write::Action;

thread_local! {
    /// The last refusal of an agent or its flags on this thread, as it is said, with its key.
    static REFUSED: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// Notes a refusal under `key`, for the command it ends to keep.
pub(super) fn note(key: &str, message: &str) {
    if key.starts_with("agents.") || key.starts_with("run.") {
        let refusal = (key.to_owned(), message.to_owned());
        REFUSED.with(|refused| *refused.borrow_mut() = Some(refusal));
    }
}

/// Keeps a blocked Receipt of `call` when a refused start is what it answered; what else the
/// company forbids leaves none, as the app asks for some of it again and again.
pub fn after(call: &Call, answered: Option<ExitCode>) -> Option<ExitCode> {
    let refused = REFUSED.with(|refused| refused.borrow_mut().take());
    let Some((key, message)) = refused.filter(|_| answered != Some(ExitCode::SUCCESS)) else {
        return answered;
    };
    if last_failure().is_none_or(|(code, said)| code != "managed_blocked" || said != message) {
        return answered;
    }
    // The refusal stands whether or not it could be kept.
    let _ = keep(call, &key, &message);
    answered
}

fn keep(call: &Call, key: &str, message: &str) -> Option<()> {
    let config = crate::profile::config::loaded(call).ok()?;
    let secrets = crate::decisions::guardrail::secrets(Some(&config))?;
    let vault = crate::receipts::write::vault_for(call)?.ok()?;
    // A goal or a prompt given as a word may hold a key.
    let argv = crate::cli::dispatch::argv()?;
    let argv: Vec<String> = argv
        .iter()
        .map(|word| crate::shared::redact::text(word, &secrets))
        .collect();
    let named = |name: &str| {
        call.values
            .value(name)
            .or(call.one(name))
            .map(str::to_owned)
    };
    let action = Action {
        kind_type: "action",
        kind: "guardrail",
        summary: format!("Could not run mesa {}: {message}", call.name),
        project: named("project"),
        session: None,
        agent: named("agent"),
        actor: crate::profile::context::window_id(),
        status: "blocked",
        inputs: json!({"command": call.name}),
        outputs: json!({"error": {"code": "managed_blocked", "message": message}, "key": key}),
        ..Action::default()
    };
    let profile = crate::profile::context::current(call);
    let now = crate::shared::state::now_ms();
    crate::receipts::write::write(&vault, &profile, &argv, action, now).map(drop)
}
