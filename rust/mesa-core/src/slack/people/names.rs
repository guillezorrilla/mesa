//! What people in Slack are called: for a person to read, never to check (ADR-0040).

use serde_json::{Value, json};

use crate::shared::text::untrusted::short;
use crate::slack::api::{self, Refused};
use crate::slack::posting::escape::escaped;

/// The name `member` shows in Slack, cleaned; none when they have none.
pub(crate) fn name(bot: &str, member: &str) -> Result<Option<String>, Refused> {
    let found = api::call("users.info", bot, &[("user", member)])?;
    Ok(shown(&found["user"]))
}

/// The name a `user` of Slack's shows, cleaned.
pub(crate) fn shown(user: &Value) -> Option<String> {
    [
        &user["profile"]["display_name"],
        &user["profile"]["real_name"],
        &user["name"],
    ]
    .into_iter()
    .filter_map(|name| short(name.as_str()?, 60))
    .find(|name| !name.is_empty())
}

/// `name` with the member id beside it, or the id alone.
pub(crate) fn label(name: Option<&str>, member: &str) -> String {
    name.map_or_else(|| member.to_owned(), |name| format!("{name} ({member})"))
}

/// `member` as JSON: the id, and the `name` when there is one.
pub(crate) fn person(name: Option<&str>, member: &str) -> Value {
    let mut person = json!({"id": member});
    if let Some(name) = name {
        person["name"] = json!(name);
    }
    person
}

/// What the owner of the app is called in a message, ready to post.
pub(crate) fn owner(bot: &str, slack: &Value) -> String {
    let name = slack["me"].as_str().and_then(|me| name(bot, me).ok()?);
    name.map_or_else(|| "its owner".into(), |name| escaped(&name))
}
