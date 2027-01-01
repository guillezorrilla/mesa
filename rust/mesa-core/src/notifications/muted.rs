//! The bots the person muted: their notices stay in the Inbox, unread, and make no banner, sound or
//! phone push.

use serde_json::Value;

use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;

/// The muted bots' names, with whose session each is.
pub(super) struct Muted {
    names: Vec<String>,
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
        let muted = bots.iter().filter(|bot| bot["muted"] == true);
        let names: Vec<String> = muted
            .filter_map(|bot| bot["name"].as_str().map(str::to_owned))
            .collect();
        // Most profiles mute none, and the Inbox is read often.
        let records = match names.is_empty() {
            true => Vec::new(),
            false => records.to_vec(),
        };
        Muted {
            names,
            crew: Crew::of(records),
        }
    }

    /// Whether the notice `item` is of one: about a session of its, or naming it as its `bot`.
    pub fn covers(&self, item: &Value) -> bool {
        let of_session = || self.crew.bot_of(item["session"].as_str()?);
        let bot = item["bot"].as_str().or_else(of_session);
        bot.is_some_and(|bot| self.names.iter().any(|name| name == bot))
    }
}
