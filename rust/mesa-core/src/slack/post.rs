//! What Mesa writes in Slack, always where a mention it heard was made (ADR-0040).

use std::time::Duration;

use serde_json::Value;

use crate::slack::api::{self, RATE_LIMITED, Refused};
use crate::slack::mentions::thread;

/// Slack fetches no URL in what Mesa writes.
const UNFETCHED: [(&str, &str); 2] = [("unfurl_links", "false"), ("unfurl_media", "false")];
/// How often a message Slack limits is sent again.
const TRIES: u32 = 5;

/// `text`, which has what Slack reads as a mention or a link escaped already, posted as `bot` in the
/// thread of `mention`: the message's `ts`. Only the thread has it.
pub(crate) fn post(bot: &str, mention: &Value, text: &str) -> Result<String, Refused> {
    let mut args = vec![
        ("channel", mention["channel"].as_str().unwrap_or_default()),
        ("thread_ts", thread(mention).as_str().unwrap_or_default()),
        ("text", text),
    ];
    args.extend(UNFETCHED);
    let mut tries = 0;
    loop {
        tries += 1;
        match api::call("chat.postMessage", bot, &args) {
            Ok(posted) => return Ok(posted["ts"].as_str().unwrap_or_default().to_owned()),
            Err(refused) if refused.code == RATE_LIMITED && tries < TRIES => {
                std::thread::sleep(Duration::from_secs(refused.wait.unwrap_or(1)));
            }
            Err(refused) => return Err(refused),
        }
    }
}

/// `text` shown to the author of `mention` and nobody else. Slack shows such a note in a thread only
/// where one is already going on.
pub(crate) fn whisper(bot: &str, mention: &Value, text: &str) -> Result<Value, Refused> {
    let s = |key: &str| mention[key].as_str().unwrap_or_default();
    let mut args = vec![
        ("channel", s("channel")),
        ("user", s("user")),
        ("text", text),
    ];
    args.extend(UNFETCHED);
    if mention.get("threadTs").is_some() {
        args.push(("thread_ts", s("threadTs")));
    }
    api::call("chat.postEphemeral", bot, &args)
}
