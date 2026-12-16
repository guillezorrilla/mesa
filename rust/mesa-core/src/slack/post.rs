//! What Mesa writes in a thread, always the thread of a mention it heard (ADR-0040).

use std::time::Duration;

use serde_json::Value;

use crate::slack::api::{self, RATE_LIMITED, Refused};
use crate::slack::asks::thread;

/// How often a message Slack limits is sent again.
const TRIES: u32 = 5;

/// `text`, which has what Slack reads as a mention or a link escaped already, posted as `bot` in the
/// thread of `mention`: the message's `ts`. Slack fetches no URL in it, and only the thread has it.
pub(crate) fn post(bot: &str, mention: &Value, text: &str) -> Result<String, Refused> {
    let args = [
        ("channel", mention["channel"].as_str().unwrap_or_default()),
        ("thread_ts", thread(mention).as_str().unwrap_or_default()),
        ("text", text),
        ("unfurl_links", "false"),
        ("unfurl_media", "false"),
    ];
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
