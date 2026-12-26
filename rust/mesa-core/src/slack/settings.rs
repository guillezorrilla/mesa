//! The connected Slack app as the profile config's `slack` keeps it: nothing in it is secret.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::*;

/// `slack` in the config schema.
pub(crate) fn schema() -> S {
    let member = || Pattern(member_id, "must be a Slack member id, as U012AB3CD");
    obj(vec![
        ("teamId", text()),
        ("team", text()),
        // The workspace's, with its last slash.
        ("url", text()),
        ("appId", opt(text())),
        ("botUserId", text()),
        // The person's own member id.
        ("me", member()),
        // Who else may ask, and whether they may now.
        ("askers", def(list(member()), json!([]))),
        ("asks", def(Bool, json!(true))),
        // The id of the bot asked when a mention names none.
        ("defaultBot", opt(text())),
    ])
}

/// A Slack member's id: U or W, then capitals and digits.
pub(crate) fn member_id(id: &str) -> bool {
    (3..=30).contains(&id.len())
        && id.starts_with(['U', 'W'])
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// Whether `slack` lets `user`, who is not the person, ask.
pub(crate) fn asker(slack: &Value, user: &str) -> bool {
    slack["askers"]
        .as_array()
        .is_some_and(|a| a.iter().any(|id| id == user))
}

/// What a command that needs Slack says without it.
pub(crate) fn not_connected() -> Failure {
    Failure::new(
        "not_found",
        "Slack is not connected: run mesa slack connect",
    )
}

/// The connected app's settings, for a command that needs Slack.
pub(crate) fn connected(call: &Call) -> Result<Value, Failure> {
    read(call)?.ok_or_else(not_connected)
}

/// The connected app's settings, none when Slack is not connected.
pub(crate) fn read(call: &Call) -> Result<Option<Value>, Failure> {
    let config = crate::profile::config::opened(call)?;
    Ok(config.get("slack").cloned())
}
