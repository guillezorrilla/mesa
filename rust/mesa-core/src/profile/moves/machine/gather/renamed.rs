//! The records and lists that go to a machine, changed to name the folders there.

use std::path::Path;

use serde_json::Value;

use super::Gathered;
use crate::hooks::signals as hooks;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::shelves::lists;

impl Gathered<'_> {
    /// Has what the lists and records say name the folders there.
    pub(in crate::profile::moves::machine) fn renamed(&mut self) {
        let events = self.from.path("sessions").join("events");
        for item in self.sorted.goes.iter_mut().flat_map(|unit| &mut unit.items) {
            let record =
                matches!(&item.shelf, Shelf::Profile(path) if path.starts_with("sessions/"));
            let list = match item.shelf {
                Shelf::List(list, _) => Some(list),
                _ if record => None,
                _ => continue,
            };
            let Some(mut value) = item
                .next
                .as_deref()
                .and_then(|b| serde_json::from_slice(b).ok())
            else {
                continue;
            };
            self.map.value(&mut value);
            if record {
                last_reply(&mut value, &events);
            }
            let (text, print) = match list {
                Some(list) => (value.to_string(), lists::print(list, &value)),
                None => {
                    let text = format!("{}\n", crate::shared::formats::js_json::pretty(&value));
                    let print = crate::shared::hash::sha256(text.as_bytes());
                    (text, print)
                }
            };
            item.next = Some(text.into_bytes());
            item.becomes = print;
        }
    }
}

/// Gives an ended session's record its last reply, which Mesa there else adds at its first look, and the
/// record would read as changed there.
fn last_reply(record: &mut Value, events: &Path) {
    let ended = !record["endedAt"].is_null() && record.get("finalReply").is_none();
    let id = record["id"].as_str().unwrap_or_default();
    if ended && let Some(events) = hooks::read(events, id) {
        record["finalReply"] = hooks::last_reply(&events).unwrap_or(Value::Null);
    }
}
