//! The connected Slack app as the profile config's `slack` keeps it: nothing in it is secret.

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::schema::*;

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

/// The connected app's settings, none when Slack is not connected.
pub(crate) fn read(call: &Call) -> Result<Option<Value>, Failure> {
    let config = crate::profile::config::opened(call)?;
    Ok(config.get("slack").cloned())
}
