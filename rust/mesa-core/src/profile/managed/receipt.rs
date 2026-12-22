//! The Receipt of a start the Managed config refused: `mesa receipts --kind guardrail` shows what was
//! asked for and which agent it was.

use std::cell::RefCell;
use std::process::ExitCode;

use serde_json::json;

use super::rules::BLOCKED;
use crate::cli::dispatch::Call;
use crate::cli::output::last_failure;
use crate::receipts::write::Action;

thread_local! {
    /// The refusals of an agent or its flags in this command, as they are said, each after its key.
    static REFUSED: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

/// Notes a refusal under `key`, for the command it ends to keep.
pub(super) fn note(key: &str, message: &str) {
    if key.starts_with("agents.") || key.starts_with("run.") {
        let refusal = (key.to_owned(), message.to_owned());
        REFUSED.with(|refused| refused.borrow_mut().push(refusal));
    }
}

/// Keeps a blocked Receipt of `call` when a refused start is what it answered; what else the
/// company forbids leaves none, as the app asks for some of it again and again.
pub fn after(call: &Call, answered: Option<ExitCode>) -> Option<ExitCode> {
    let refused = REFUSED.with(|refused| std::mem::take(&mut *refused.borrow_mut()));
    if refused.is_empty() || answered == Some(ExitCode::SUCCESS) {
        return answered;
    }
    let failed = last_failure().filter(|(code, _)| *code == BLOCKED);
    if let Some((_, message)) = failed
        && let Some((key, _)) = refused.iter().find(|(_, said)| *said == message)
    {
        // The refusal stands whether or not it could be kept.
        let _ = keep(call, key, &message);
    }
    answered
}

/// `after`, for a start that Mesa makes by itself and whose command goes on: a queued one, or an
/// Automation's. `code` and `message` are what it failed with.
pub fn unasked(call: &Call, code: &str, message: &str) {
    let refused = REFUSED.with(|refused| refused.borrow().clone());
    let found = refused.iter().find(|(_, said)| said == message);
    if let Some((key, _)) = found.filter(|_| code == BLOCKED) {
        let _ = keep(call, key, message);
    }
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
        outputs: json!({"error": {"code": BLOCKED, "message": message}, "key": key}),
        ..Action::default()
    };
    let profile = crate::profile::context::current(call);
    let now = crate::shared::state::now_ms();
    crate::receipts::write::write(&vault, &profile, &argv, action, now).map(drop)
}
