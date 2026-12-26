//! The records a person moved here from another profile (`mesa profile move`): the Audit log leaves
//! them out until a person agrees that they go in (`mesa audit include`), as the company that
//! collects this profile was not there when they were made. The mark is on disk before the first
//! record is, and one that does not read holds everything.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::audit::event::{self, Event};
use crate::audit::line::Entry;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::iso_ms;

/// What is held.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Moved {
    /// Each session, and when it was moved: what it did before is held.
    pub sessions: BTreeMap<String, String>,
    /// Receipts by id, also when one is changed later.
    pub receipts: BTreeSet<String>,
}

fn file(call: &Call) -> PathBuf {
    event::folder(call).join("moved.json")
}

impl Moved {
    pub fn count(&self) -> usize {
        self.sessions.len() + self.receipts.len()
    }

    /// Whether `entry` is of before the move. `from` is the session a resumed one goes on from: its
    /// transcript begins with what that one did.
    pub(super) fn holds(&self, entry: &Entry, from: &dyn Fn(&str) -> Option<String>) -> bool {
        let Some(target) = entry.target.as_deref() else {
            return false;
        };
        if self.receipts.contains(target) {
            return true;
        }
        if !["session", "usage"].contains(&entry.kind) {
            return false;
        }
        let mut id = Some(target.to_owned());
        // A circle of records ends somewhere too.
        for _ in 0..100 {
            let Some(this) = id else { return false };
            if let Some(moved) = self.sessions.get(&this) {
                return match (iso_ms(&entry.at), iso_ms(moved)) {
                    (Some(at), Some(moved)) => at <= moved,
                    _ => true,
                };
            }
            id = from(&this);
        }
        true
    }
}

/// What is held in this profile; the error of a mark that does not read.
pub(crate) fn read(call: &Call) -> Result<Moved, Failure> {
    read_file(&file(call))
}

fn read_file(file: &Path) -> Result<Moved, Failure> {
    match std::fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| {
            let shown = file.display();
            Failure::new(
                "invalid_config",
                format!("{shown} does not read, so nothing goes into the audit log"),
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Moved::default()),
        Err(e) => {
            let shown = file.display().to_string();
            Err(Failure::internal(crate::shared::state::node_error(
                &e, "open", &shown,
            )))
        }
    }
}

fn change<T>(call: &Call, change: impl FnOnce(&mut Moved) -> T) -> Result<T, Failure> {
    let file = file(call);
    event::private_folder(&event::folder(call))
        .ok_or_else(|| Failure::internal(format!("{}: could not be made", file.display())))?;
    crate::shared::locked::with_file_lock(&file, || {
        let mut moved = read_file(&file)?;
        let out = change(&mut moved);
        let text = serde_json::to_vec_pretty(&moved).unwrap_or_default();
        crate::shared::state::written(&file, &text, 0o600)?;
        Ok(out)
    })?
}

/// Holds `more` too. A session held already keeps its time.
pub(crate) fn hold(call: &Call, more: &Moved) -> Result<(), Failure> {
    change(call, |moved| {
        for (id, at) in &more.sessions {
            moved.sessions.entry(id.clone()).or_insert(at.clone());
        }
        moved.receipts.extend(more.receipts.iter().cloned());
    })
}

/// No longer holds what `gone` names: a move taken back removed those records.
pub(crate) fn forget(call: &Call, gone: &Moved) -> Result<(), Failure> {
    change(call, |moved| {
        moved
            .sessions
            .retain(|id, _| !gone.sessions.contains_key(id));
        moved.receipts.retain(|id| !gone.receipts.contains(id));
    })
}

/// The person agrees: what is held goes in as new lines, after the last one.
pub(in crate::audit) fn include(call: &Call) -> Result<Value, Failure> {
    let moved = change(call, std::mem::take)?;
    let data = json!({"sessions": moved.sessions.len(), "receipts": moved.receipts.len()});
    if moved.count() > 0 {
        event::note(
            call,
            Event {
                action: "records.included",
                data: data.clone(),
                ..Event::default()
            },
        );
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: &'static str, target: &str, at: &str) -> Entry {
        Entry {
            id: "x".into(),
            kind,
            at: at.into(),
            project: None,
            action: "x".into(),
            target: Some(target.into()),
            result: "ok",
            reason: None,
            data: serde_json::Map::new(),
        }
    }

    #[test]
    fn what_a_moved_session_did_before_is_held_and_what_it_does_after_is_not() {
        let moved = Moved {
            sessions: [("aa000001".into(), "2026-02-01T00:00:00.000Z".into())].into(),
            receipts: ["R1".into()].into(),
        };
        let from = |id: &str| (id == "bb000001").then(|| "aa000001".to_owned());
        let holds = |kind, target: &str, at: &str| moved.holds(&entry(kind, target, at), &from);
        assert!(holds("usage", "aa000001", "2026-01-31T23:00:00Z"));
        assert!(!holds("usage", "aa000001", "2026-02-01T00:00:01Z"));
        assert!(holds("session", "aa000001", "no time"));
        // A session that goes on from it reads the same transcript.
        assert!(holds("usage", "bb000001", "2026-01-31T23:00:00Z"));
        assert!(!holds("usage", "cc000001", "2026-01-31T23:00:00Z"));
        assert!(holds("receipt", "R1", "2026-03-01T00:00:00Z"));
        assert!(!holds("receipt", "R2", "2026-01-01T00:00:00Z"));
        assert!(!holds("event", "aa000001", "2026-01-01T00:00:00Z"));
        let circle = |_: &str| Some("dd000001".to_owned());
        assert!(moved.holds(&entry("usage", "dd000001", "2026-01-01T00:00:00Z"), &circle));
    }
}
