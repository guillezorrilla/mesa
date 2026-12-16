//! The Inbox's notice of each person who asked from Slack and may not.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::notifications::inbox::automation_item;
use crate::slack::names::label;
use crate::slack::{mentions, settings};

/// One item per person refused, their latest, until they are allowed.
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
    latest.iter().filter_map(|m| item(&slack, m)).collect()
}

fn item(slack: &Value, mention: &Value) -> Option<Value> {
    let user = mention["user"].as_str()?;
    let who = label(mention["name"].as_str(), user);
    let channel = format!(
        "{}archives/{}",
        slack["url"].as_str()?,
        mention["channel"].as_str()?
    );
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
