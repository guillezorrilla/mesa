//! The head a person was shown against the one there is now: a merge and a review are of what they read.

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Whether two hashes name one commit; Bitbucket shortens its own.
pub(super) fn same(a: &str, b: &str) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Refuses when the head of `pr` is not the `--head` it was given, saying what was `not_done`.
pub(super) fn as_shown(
    call: &Call,
    now: Option<&str>,
    pr: &str,
    not_done: &str,
) -> Result<(), Failure> {
    let Some(shown) = call.values.value("head") else {
        return Ok(());
    };
    if shown.len() < 7 || !shown.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Failure::usage(
            "--head is a commit's hash, of 7 characters or more",
        ));
    }
    match now {
        Some(now) if same(shown, now) => Ok(()),
        Some(now) => Err(moved(pr, now, not_done)),
        None => Err(Failure::internal(format!(
            "the head of {pr} could not be read, so {not_done}"
        ))),
    }
}

pub(super) fn moved(pr: &str, now: &str, not_done: &str) -> Failure {
    let message = format!("{pr} has new commits since you read it, so {not_done}");
    Failure::usage(message).with(json!({"refused": "moved", "head": now}))
}
