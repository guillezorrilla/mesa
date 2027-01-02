//! An ask by someone who may not ask: its run, which never runs, and the Inbox's notice of it.

use serde_json::{Map, Value};

use crate::bots::asks::settings::{TAGS, name_of};
use crate::notifications::items::{automation_item, of_bot};
use crate::notifications::muted::NEEDS_YOU;

/// The runs of `ledger` without the earlier ask that `refused` takes the place of: one notice for each
/// person a bot does not take asks from, however often they ask.
pub(crate) fn replace(ledger: &mut Map<String, Value>, rule: &Value, refused: &Value) {
    let same = |run: &Value| {
        let was = &run["trigger"];
        was["refused"] == true
            && run["rule"]["bot"] == rule["bot"]
            && was["source"] == refused["source"]
            && was.get("login") == refused.get("login")
    };
    if let Some(runs) = ledger.get_mut("runs").and_then(Value::as_array_mut) {
        runs.retain(|run| !same(run));
    }
}

/// Why the ask `trigger` of the bot `bot` was not sent.
pub(crate) fn reason(bot: &str, trigger: &Value) -> String {
    let s = |key: &str| trigger[key].as_str().unwrap_or_default();
    let asker = match trigger["login"].as_str() {
        Some(login) => format!("{}:{login}", s("source")),
        None if s("source") == "clickup" => {
            return format!(
                "ClickUp does not say who tagged {}. To take every tag there, add {TAGS} to who can ask {bot}.",
                s("ticket")
            );
        }
        None => return format!("Mesa could not tell who put the label on {}.", s("ticket")),
    };
    format!(
        "Nothing was sent. To let them ask, add {asker} to who can ask {bot}. {}",
        s("url")
    )
}

/// One item per refused ask that `runs` holds.
pub(crate) fn items(runs: &[Value]) -> Vec<Value> {
    let refused = runs.iter().filter(|r| r["trigger"]["refused"] == true);
    let item = |run: &Value| {
        let (bot, trigger) = (run["rule"]["bot"].as_str()?, &run["trigger"]);
        let who = trigger["author"].as_str().unwrap_or("Someone");
        let place = name_of(trigger["source"].as_str()?);
        let item = automation_item(
            &trigger["at"],
            format!("{who} asked {bot} on {place}, but may not"),
            run["reason"].clone(),
            format!("asked:{}", run["id"].as_str()?),
            "inbox",
        );
        Some(of_bot(item, &run["rule"]["bot"], NEEDS_YOU))
    };
    refused.filter_map(item).collect()
}
