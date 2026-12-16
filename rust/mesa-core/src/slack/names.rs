//! What people in Slack are called: for a person to read, never to check (ADR-0040).

use serde_json::Value;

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

/// The link to the channel of `mention` in the connected workspace: a channel's name needs a scope
/// Mesa does not ask for.
pub(crate) fn channel(slack: &Value, mention: &Value) -> String {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    format!(
        "{}archives/{}",
        text(&slack["url"]),
        text(&mention["channel"])
    )
}

/// `text` with nothing Slack would read as a mention, a channel or a link.
pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `text` as its author wrote it, from what Slack sends.
pub(crate) fn unescaped(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// What the owner of the app is called in a message, ready to post.
pub(crate) fn owner(bot: &str, slack: &Value) -> String {
    let name = slack["me"].as_str().and_then(|me| name(bot, me).ok()?);
    name.map_or_else(|| "its owner".into(), |name| escaped(&name))
}
