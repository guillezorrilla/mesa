//! What people in Slack are called: for a person to read, never to check (ADR-0040).

use crate::shared::untrusted::short;
use crate::slack::api::{self, Refused};

/// The name `member` shows in Slack, cleaned; none when they have none.
pub(crate) fn name(bot: &str, member: &str) -> Result<Option<String>, Refused> {
    let found = api::call("users.info", bot, &[("user", member)])?;
    let user = &found["user"];
    Ok([
        &user["profile"]["display_name"],
        &user["profile"]["real_name"],
        &user["name"],
    ]
    .into_iter()
    .filter_map(|name| short(name.as_str()?, 60))
    .find(|name| !name.is_empty()))
}

/// `name` with the member id beside it, or the id alone.
pub(crate) fn label(name: Option<&str>, member: &str) -> String {
    name.map_or_else(|| member.to_owned(), |name| format!("{name} ({member})"))
}

/// `text` with nothing Slack would read as a mention, a channel or a link.
pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
