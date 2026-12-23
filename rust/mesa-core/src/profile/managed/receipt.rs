//! What is kept of an act the Managed config refused: an event of the Audit log for each, and for a
//! start a Receipt too, so that `mesa receipts --kind guardrail` shows what was asked for and which
//! agent it was.

use std::cell::RefCell;
use std::process::ExitCode;

use serde_json::json;

use super::rules::BLOCKED;
use crate::audit::event::{self, Event};
use crate::cli::dispatch::Call;
use crate::cli::output::last_failure;
use crate::receipts::write::Action;

thread_local! {
    /// The refusals in this command, as they are said, each after its key.
    static REFUSED: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

/// Notes a refusal under `key`, for the command it ends to keep.
pub(super) fn note(key: &str, message: &str) {
    let refusal = (key.to_owned(), message.to_owned());
    REFUSED.with(|refused| {
        let mut refused = refused.borrow_mut();
        // A process that lives long is refused the same again and again.
        if !refused.contains(&refusal) {
            refused.push(refusal);
        }
    });
}

/// Whether `key` is about an agent or how it starts.
fn of_agents(key: &str) -> bool {
    key.starts_with("agents.") || key.starts_with("run.")
}

/// Notes the refusal that `call` answered, and keeps a blocked Receipt when it was of a start; what
/// else the company forbids leaves none, as the app asks for some of it again and again.
pub fn after(call: &Call, answered: Option<ExitCode>) -> Option<ExitCode> {
    if answered != Some(ExitCode::SUCCESS)
        && last_failure().is_some_and(|(code, _)| code == crate::signin::LOCKED)
    {
        crate::signin::tell(call);
    }
    let refused = REFUSED.with(|refused| std::mem::take(&mut *refused.borrow_mut()));
    if refused.is_empty() || answered == Some(ExitCode::SUCCESS) {
        return answered;
    }
    if let Some((code, message)) = last_failure()
        // Some callers say more after it.
        && let Some((key, said)) = refused.iter().find(|(_, said)| message.contains(said))
    {
        tell(call, key);
        // The refusal stands whether or not it could be kept.
        if code == BLOCKED && of_agents(key) && *said == message {
            let _ = keep(call, key, &message);
        }
    }
    answered
}

/// `after`, for a start that Mesa makes by itself and whose command goes on: a queued one, or an
/// Automation's. `code` and `message` are what it failed with.
pub fn unasked(call: &Call, code: &str, message: &str) {
    if code == crate::signin::LOCKED {
        crate::signin::tell(call);
    }
    let refused = REFUSED.with(|refused| refused.borrow().clone());
    let found = refused.iter().find(|(_, said)| said == message);
    if let Some((key, _)) = found.filter(|_| code == BLOCKED) {
        tell(call, key);
        if of_agents(key) {
            let _ = keep(call, key, message);
        }
    }
}

fn named(call: &Call, name: &str) -> Option<String> {
    call.values
        .value(name)
        .or(call.one(name))
        .map(str::to_owned)
}

/// The event of a refusal under `key`. What stood in the command is in it only when it is one word:
/// a goal may have been given where a project belongs.
fn tell(call: &Call, key: &str) {
    let word = |name: &str| named(call, name).filter(|w| crate::audit::word(w).is_some());
    let (agent, project) = (word("agent"), word("project"));
    let event = Event {
        action: match of_agents(key) {
            true => "agent.refused",
            false => "action.refused",
        },
        target: agent.as_deref().or(Some(&call.name)),
        result: "refused",
        reason: Some(key),
        project: project.as_deref(),
        data: json!({"command": call.name}),
    };
    event::note(call, event);
}

fn keep(call: &Call, key: &str, message: &str) -> Option<()> {
    let config = crate::profile::config::loaded(call).ok()?;
    let secrets = crate::decisions::guardrail::secrets(Some(&config))?;
    let vault = crate::receipts::write::vault_for(call)?.ok()?;
    // A goal or a prompt given as a word may hold a key.
    let argv = crate::cli::dispatch::argv()?;
    let argv: Vec<String> = argv
        .iter()
        .map(|word| crate::shared::text::redact::text(word, &secrets))
        .collect();
    let action = Action {
        kind_type: "action",
        kind: "guardrail",
        summary: format!("Could not run mesa {}: {message}", call.name),
        project: named(call, "project"),
        session: None,
        agent: named(call, "agent"),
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
