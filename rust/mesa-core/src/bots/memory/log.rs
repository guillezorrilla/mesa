//! The profile's `bot-memory.yaml`: for each bot how often its memory is tidied, how the last time
//! went, and its newest changes, each with what Undo needs.

use std::path::Path;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::bots::entries::Entries;
use crate::bots::memory::{archive, changes};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::*;
use crate::shared::formats::yaml_list;

pub(crate) const KEPT: Entries = Entries {
    file: "bot-memory.yaml",
    header: "What changed in the memory of each bot: see mesa bots memory <name>.",
    schema,
    // Never tidied and never changed.
    blank: |bot| json!({"bot": bot["id"], "every": "off", "kept": [], "changes": []}),
};
/// How many changes of a bot can be undone.
const CHANGES: usize = 20;

fn schema() -> S {
    let took = obj(vec![
        ("text", text()),
        (
            "how",
            Enum(&["edited", "removed", "merged", "replaced", "moved"]),
        ),
        ("after", opt(text())),
        ("to", opt(text())),
    ]);
    let change = obj(vec![
        ("id", text()),
        ("at", Time),
        ("how", Enum(&["added", "edited", "removed", "tidied"])),
        ("by", Enum(&["person", "bot", "upkeep"])),
        ("took", list(took)),
        ("gave", list(text())),
        ("learned", opt(PosInt)),
        // The day the archive says of it, which the clock of another place would not.
        ("day", opt(text())),
        ("undone", opt(Time)),
    ]);
    let last = obj(vec![
        ("at", Time),
        ("outcome", Enum(&["tidied", "nothing", "skipped", "failed"])),
        ("reason", opt(text())),
        ("change", opt(text())),
    ]);
    list(obj(vec![
        ("bot", text()),
        (
            "every",
            def(Enum(&["off", "nightly", "weekly"]), json!("off")),
        ),
        // When the schedule last had its turn, or was turned on.
        ("since", opt(Time)),
        ("last", opt(last)),
        // Marks of the lines the last tidy-up left, and of those an Undo brought back.
        ("seen", opt(list(text()))),
        ("kept", def(list(text()), json!([]))),
        ("changes", def(list(change), json!([]))),
    ]))
}

/// A line by its mark, so the log does not hold the whole memory a second time.
pub(crate) fn mark(line: &str) -> String {
    crate::shared::hash::hex(&Sha256::digest(line.as_bytes())[..8])
}

/// Whether `entry` has `line` under `key`.
pub(crate) fn has(entry: &Value, key: &str, line: &str) -> bool {
    let marks = entry[key].as_array();
    marks.is_some_and(|marks| marks.contains(&json!(mark(line))))
}

/// Adds `change` of `bot`'s memory, numbered and dated, and gives its id.
pub(crate) fn add(call: &Call, bot: &Value, mut change: Value) -> Result<String, Failure> {
    change["at"] = json!(crate::shared::state::now_iso());
    KEPT.update(call, bot, |entry| {
        let mut all = entry["changes"].as_array().cloned().unwrap_or_default();
        let id = format!("m{}", yaml_list::next_number(&all, 'm'));
        change["id"] = json!(id);
        all.push(change);
        yaml_list::keep_newest(&mut all, CHANGES, |_| false);
        entry["changes"] = json!(all);
        id
    })
}

/// Undoes the change `id` of `bot`, its newest when none is named, in the note's `body`, and gives
/// it for `undone`.
pub(crate) fn undo(
    call: &Call,
    bot: &Value,
    id: Option<&str>,
    body: &mut String,
) -> Result<Value, Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let entry = KEPT.of(call, bot)?;
    let mut changes = entry["changes"].as_array().into_iter().flatten().rev();
    let found = changes.find(|change| match id {
        Some(id) => change["id"] == id,
        None => change["undone"].is_null(),
    });
    let Some(change) = found else {
        let message = match id {
            Some(id) => format!("no change {id} of {name}'s memory; see mesa bots memory {name}"),
            None => format!("nothing to undo in {name}'s memory"),
        };
        return Err(Failure::new("not_found", message));
    };
    let id = change["id"].as_str().unwrap_or_default();
    if !change["undone"].is_null() {
        return Err(Failure::usage(format!("{id} was undone already")));
    }
    if !changes::undo(body, change) {
        let message = format!("the line of {id} was changed since: change it by hand");
        return Err(Failure::usage(message));
    }
    Ok(change.clone())
}

/// Keeps that `change` was undone, once the note has its lines again: they leave the archive.
pub(crate) fn undone(
    call: &Call,
    vault: &Path,
    bot: &Value,
    change: &Value,
) -> Result<(), Failure> {
    let tidied = change["how"] == "tidied";
    let took = change["took"].as_array().cloned().unwrap_or_default();
    if tidied {
        let name = bot["name"].as_str().unwrap_or_default();
        let day = change["day"].as_str().unwrap_or_default();
        archive::keep(vault, name, &took, day, true)?;
    }
    KEPT.update(call, bot, |entry| {
        let changes = entry["changes"].as_array_mut().into_iter().flatten();
        for each in changes.filter(|each| each["id"] == change["id"]) {
            each["undone"] = json!(crate::shared::state::now_iso());
        }
        if tidied {
            // The next tidy-up leaves what the person brought back, and waits for something new.
            let back = took.iter().filter_map(|took| took["text"].as_str());
            let back: Vec<Value> = back.map(|line| json!(mark(line))).collect();
            for key in ["kept", "seen"] {
                let had = entry[key].as_array().cloned().unwrap_or_default();
                entry[key] = json!([had, back.clone()].concat());
            }
        }
    })
}
