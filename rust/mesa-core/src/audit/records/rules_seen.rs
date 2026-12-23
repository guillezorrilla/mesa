//! The managed config as this profile's scheduler last saw it, so that it being there, changing, breaking
//! and going are events (docs/audit-log.md). A line names its keys and never a value: of each only
//! a hash is kept, on this Mac.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::audit::event::{self, Event};
use crate::cli::dispatch::Call;
use crate::profile::managed;
use crate::shared::hash::sha256;

#[derive(Default, Deserialize, Serialize)]
struct Seen {
    /// It could not be used.
    broken: bool,
    /// The keys of the last one that could, each with a hash of its value.
    keys: BTreeMap<String, String>,
}

/// Looks at the managed config and notes what became of it since the last look.
pub fn look(call: &Call) {
    let file = event::folder(call).join("rules.json");
    let read = std::fs::read(&file).ok();
    let before: Option<Seen> = read.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let note = |action, result, reason, data| {
        event::note(
            call,
            Event {
                action,
                result,
                reason,
                data,
                ..Event::default()
            },
        );
    };
    let seen = match managed::current() {
        Err(why) => {
            if before.as_ref().is_some_and(|seen| seen.broken) {
                return;
            }
            let data = json!({"why": why.message});
            note("config.invalid", "failed", Some("managed_invalid"), data);
            let keys = before.unwrap_or_default().keys;
            Seen { broken: true, keys }
        }
        Ok(None) => {
            if let Some(before) = before {
                let keys: Vec<String> = before.keys.into_keys().collect();
                note("config.removed", "", None, json!({"keys": keys}));
                let _ = std::fs::remove_file(&file);
            }
            return;
        }
        Ok(Some(managed)) => {
            let print = |value: &Value| sha256(value.to_string().as_bytes());
            let keys = managed.each().map(|(key, v)| (key.to_owned(), print(v)));
            let keys: BTreeMap<String, String> = keys.collect();
            match before {
                Some(seen) if seen.keys == keys && !seen.broken => return,
                Some(seen) if seen.keys != keys && !seen.keys.is_empty() => {
                    note("config.changed", "", None, differences(&seen.keys, &keys));
                }
                _ => {
                    let names: Vec<&String> = keys.keys().collect();
                    note("config.read", "", None, json!({"keys": names}));
                }
            }
            Seen {
                broken: false,
                keys,
            }
        }
    };
    let bytes = serde_json::to_vec(&seen).unwrap_or_default();
    let _ = crate::shared::state::write_atomic(&file, &bytes, 0o600);
}

fn differences(was: &BTreeMap<String, String>, now: &BTreeMap<String, String>) -> Value {
    let only = |these: &BTreeMap<String, String>, others: &BTreeMap<String, String>| {
        let names = these.keys().filter(|key| !others.contains_key(*key));
        names.cloned().collect::<Vec<_>>()
    };
    let changed = now
        .iter()
        .filter(|(key, print)| was.get(*key).is_some_and(|before| before != *print));
    let changed: Vec<&String> = changed.map(|(key, _)| key).collect();
    json!({"added": only(now, was), "changed": changed, "removed": only(was, now)})
}
