//! What Mesa writes in Slack, always where a mention it heard was made (ADR-0040).

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::slack::api::{self, RATE_LIMITED, Refused};
use crate::slack::escape::escaped;
use crate::slack::mentions::thread;
use crate::slack::{asks, names, settings, tokens};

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

/// `text` shown to the author of `mention` and nobody else. Slack shows such a note in a thread only
/// where one is already going on.
pub(crate) fn whisper(bot: &str, mention: &Value, text: &str) -> Result<Value, Refused> {
    let s = |key: &str| mention[key].as_str().unwrap_or_default();
    let mut args = vec![
        ("channel", s("channel")),
        ("user", s("user")),
        ("text", text),
    ];
    if mention.get("threadTs").is_some() {
        args.push(("thread_ts", s("threadTs")));
    }
    api::call("chat.postEphemeral", bot, &args)
}

/// What `text` makes of the bots, the ask's bot and the app's owner, whom Slack is asked for only
/// when named, posted in the thread of the ask `id`; a message that is not posted is the ask's error.
pub(crate) fn tell(
    call: &Call,
    file: &Path,
    id: &str,
    text: impl FnOnce(&[Value], &str, &dyn Fn() -> String) -> String,
) {
    let (Some(mention), Some(token)) = (asks::find(file, id), tokens::bot(call)) else {
        return;
    };
    let bots = store::list(call).unwrap_or_default();
    let bot = asks::bot_name(&bots, &mention).unwrap_or_default();
    let owner = || {
        let slack = settings::read(call).ok().flatten().unwrap_or_default();
        names::owner(&token, &slack)
    };
    let text = text(&bots, &escaped(&bot), &owner);
    if let Err(refused) = post(&token, &mention, &text) {
        eprintln!("{id}: the thread was not told: {}", refused.code);
        asks::note(file, id, &refused.code);
    }
}
