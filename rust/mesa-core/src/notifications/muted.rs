//! What the person silenced of each bot: all of it with `muted`, or the kinds left out of its
//! `notices`. Such a notice stays in the Inbox, unread, and makes no banner, sound or phone push.

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::notifications::hook_notice::SETUP_TITLE;
use crate::shared::formats::schema::js_trim;

pub(crate) const NEEDS_YOU: &str = "needs-you";
pub(crate) const FINISHED: &str = "finished";
pub(crate) const FAILED: &str = "failed";
/// The kinds of notices a bot sends, all of them when its record does not say.
pub(crate) const KINDS: &[&str] = &[NEEDS_YOU, FINISHED, FAILED];

/// The `notices` that `text` names, in the order of `KINDS`; `none` for no kind.
pub(crate) fn parsed(text: &str) -> Result<Value, Failure> {
    let given: Vec<&str> = match text {
        "none" => Vec::new(),
        _ => text.split(',').map(js_trim).collect(),
    };
    if given.iter().any(|kind| !KINDS.contains(kind)) {
        let message = format!(
            "notices is none or some of {}, not {text}",
            KINDS.join(", ")
        );
        return Err(Failure::usage(message));
    }
    Ok(json!(
        KINDS
            .iter()
            .filter(|kind| given.contains(kind))
            .collect::<Vec<_>>()
    ))
}

/// The kind of `item`: what its maker says it `tells`, else by what the Inbox calls it. One nobody
/// placed needs the person, as one too many is better than one missed.
fn kind(item: &Value) -> &str {
    item["tells"].as_str().unwrap_or_else(|| {
        if item["title"] == SETUP_TITLE {
            FAILED
        } else if item["kind"] == "finished" {
            FINISHED
        } else {
            NEEDS_YOU
        }
    })
}

fn silences(bot: &Value, kind: &str) -> bool {
    let sent = bot["notices"].as_array();
    bot["muted"] == true || sent.is_some_and(|sent| !sent.iter().any(|k| k == kind))
}

/// The bots that do not send every notice, with whose session each is.
pub(super) struct Muted {
    bots: Vec<Value>,
    crew: Crew,
}

impl Muted {
    /// Of the profile's bots, `records` its sessions'.
    pub fn load(call: &Call, records: &[Value]) -> Muted {
        // Bots that do not read mute nothing: a notice too many is better than one missed.
        let bots = crate::bots::store::list(call).unwrap_or_default();
        Muted::of(&bots, records)
    }

    pub fn of(bots: &[Value], records: &[Value]) -> Muted {
        let some = |bot: &&Value| KINDS.iter().any(|kind| silences(bot, kind));
        let bots: Vec<Value> = bots.iter().filter(some).cloned().collect();
        // Most profiles mute none, and the Inbox is read often.
        let records = match bots.is_empty() {
            true => Vec::new(),
            false => records.to_vec(),
        };
        Muted {
            bots,
            crew: Crew::of(records),
        }
    }

    /// Whether the notice `item`, about a session of a bot or naming it as its `bot`, is of a kind
    /// that bot does not send.
    pub fn covers(&self, item: &Value) -> bool {
        let of_session = || self.crew.bot_of(item["session"].as_str()?);
        let bot = item["bot"].as_str().or_else(of_session);
        bot.and_then(|name| self.bots.iter().find(|bot| bot["name"] == name))
            .is_some_and(|bot| silences(bot, kind(item)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bot_sends_the_kinds_it_names_and_a_muted_one_none() {
        let records = [
            json!({"id": "home0001", "bot": "scout"}),
            json!({"id": "work0001", "parent": "home0001"}),
        ];
        let items = [
            json!({"session": "work0001", "kind": "input-required", "title": "Question needs an answer"}),
            json!({"session": "work0001", "kind": "finished", "title": "Session turn finished"}),
            json!({"session": "work0001", "kind": "input-required", "title": SETUP_TITLE}),
            json!({"session": "", "kind": "automation", "bot": "scout", "tells": FAILED, "title": "t"}),
            json!({"session": "mine0001", "kind": "finished", "title": "Session turn finished"}),
        ];
        let silent = |settings: Value| -> Vec<bool> {
            let mut bot = json!({"name": "scout"});
            let given = settings.as_object().unwrap().clone();
            bot.as_object_mut().unwrap().extend(given);
            let muted = Muted::of(&[bot], &records);
            items.iter().map(|item| muted.covers(item)).collect()
        };
        assert_eq!(silent(json!({})), [false; 5]);
        assert_eq!(
            silent(json!({"notices": [NEEDS_YOU]})),
            [false, true, true, true, false]
        );
        assert_eq!(
            silent(json!({"notices": [FINISHED, FAILED]})),
            [true, false, false, false, false]
        );
        let all = [true, true, true, true, false];
        assert_eq!(silent(json!({"notices": []})), all);
        assert_eq!(silent(json!({"notices": KINDS, "muted": true})), all);
    }
}
