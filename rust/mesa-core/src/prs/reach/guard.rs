//! Who may do what goes out in a person's name (ADR-0024).

use std::path::Path;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Refuses `cannot` (the words after "cannot") when a review session asks: it reads untrusted pull
/// request text (ADR-0024).
pub fn not_in_a_review(call: &Call, cannot: &str) -> Result<(), Failure> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let profile = crate::profile::context::current(call);
    let id = || crate::profile::context::window_id().unwrap_or_default();
    let session = match crate::sessions::record::store::caller(&profile, dir) {
        None => return Err(crate::cli::commands::unreadable(dir, &id())),
        // Its record is in its own profile, so whether it reviews is not known here.
        Some((None, true)) => {
            let message = format!("session {} is of another profile and cannot {cannot}", id());
            return Err(Failure::usage(message));
        }
        Some((session, _)) => session,
    };
    match session.filter(|s| s.get("review").is_some_and(Value::is_object)) {
        None => Ok(()),
        Some(s) => {
            let id = s.get("id").and_then(Value::as_str).unwrap_or_default();
            Err(Failure::usage(format!(
                "review session {id} cannot {cannot}"
            )))
        }
    }
}

/// Refuses `what` in any agent's hands: `person_only`, and Claude Code outside Mesa too, as this goes
/// out in the person's name.
pub fn by_a_person(what: &str) -> Result<(), Failure> {
    crate::profile::context::person_only(what)?;
    match crate::profile::context::agent() {
        None => Ok(()),
        Some(_) => Err(Failure::usage(format!(
            "{what} is a person's to do, not Claude Code's: from the app, or a terminal of your own"
        ))),
    }
}
