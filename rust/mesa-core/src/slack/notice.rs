//! The Inbox's notices of Slack: each person who asked and may not, and the mentions Mesa may have
//! missed while nothing listened.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::notifications::inbox::automation_item;
use crate::shared::formats::schema::iso_ms;
use crate::shared::local_time::said;
use crate::slack::listener::mark;
use crate::slack::mentions::channel;
use crate::slack::people::names::label;
use crate::slack::{mentions, settings};

/// One item per person refused, their latest, until they are allowed, and one for the gaps.
pub(crate) fn items(call: &Call) -> Vec<Value> {
    let Ok(Some(slack)) = settings::read(call) else {
        return Vec::new();
    };
    let mut latest: Vec<Value> = Vec::new();
    for mention in mentions::all(&mentions::file(call)) {
        if mention["told"] == true {
            latest.retain(|m| m["user"] != mention["user"]);
            latest.push(mention);
        }
    }
    let refused = latest.iter().filter_map(|m| item(&slack, m));
    let gaps = mark::missed(&mark::file(call));
    refused.chain(gaps.as_ref().map(missed)).collect()
}

/// The one notice of the gaps `missed` (slack/listener/mark.rs): a new gap makes it a new notice.
pub(crate) fn missed(missed: &Value) -> Value {
    let time = |gap: &str, end: &str| {
        let at = missed[gap][end].as_str().and_then(iso_ms);
        said(at.unwrap_or_default())
    };
    let gap = |which: &str| format!("from {} to {}", time(which, "from"), time(which, "to"));
    let (title, when) = match missed["count"].as_u64() {
        Some(count) if count > 1 => (
            format!("Mesa did not hear Slack {count} times"),
            format!("The first was {}, the last {}.", gap("first"), gap("last")),
        ),
        _ => (
            "Mesa did not hear Slack for a while".to_owned(),
            format!("It was not listening {}.", gap("last")),
        ),
    };
    let detail = format!("{when} Mentions sent then may not have arrived: ask again.");
    let mut item = automation_item(
        &missed["last"]["to"],
        title,
        json!(detail),
        "slack-gap".to_owned(),
        "inbox",
    );
    item["slack"] = json!({"missed": missed});
    item
}

fn item(slack: &Value, mention: &Value) -> Option<Value> {
    let user = mention["user"].as_str()?;
    let who = label(mention["name"].as_str(), user);
    let channel = channel(slack, mention);
    let outside = mention["why"] == "other-team";
    if !outside && settings::asker(slack, user) {
        return None;
    }
    let detail = match outside {
        true => format!(
            "Nothing was sent. They are not from {}, so they cannot be allowed. {channel}",
            slack["team"].as_str()?
        ),
        false => format!(
            "Nothing was sent. To let them ask, allow them here or with mesa slack askers add {user}. {channel}"
        ),
    };
    let mut item = automation_item(
        &mention["at"],
        format!("{who} asked from Slack, but may not"),
        json!(detail),
        format!("slack:{}", mention["id"].as_str()?),
        "inbox",
    );
    item["slack"] = json!({"channel": channel});
    if !outside {
        item["slack"]["allow"] = json!(user);
    }
    Some(item)
}
