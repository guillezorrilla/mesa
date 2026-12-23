//! Mesa's own word on an ask, in the thread that asked: that it is on its way, or why not.

use std::path::Path;

use serde_json::Value;

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::slack::people::names;
use crate::slack::posting::escape::escaped;
use crate::slack::posting::post::post;
use crate::slack::{asks, settings, tokens};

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
