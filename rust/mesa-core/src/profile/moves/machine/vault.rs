//! The vault in a move to a machine: it goes whole, the way `mesa machines vault send` copies it, or note by
//! note into one that is there and that nobody used, as an undo leaves it. It is noted here note by note, so taking the move back leaves what changed there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::again::Before;
use super::there::There;
use super::wire::Seen;
use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::journal::Journal;
use crate::profile::moves::key::Key;
use crate::profile::moves::side::Side;
use crate::profile::moves::step::Step;

/// The unit that is the vault.
const KIND: &str = "vault";
const ID: &str = "notes";

pub(super) fn is(unit: &Key) -> bool {
    unit.of(KIND) == Some(ID)
}

/// What becomes of the vault.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Vault {
    /// The person left it out.
    Out,
    Goes,
    /// Note by note, into the vault that is there.
    Fills,
    /// An earlier run of this move sent it.
    Went,
    /// The machine has one of its own, there.
    Own(String),
}

/// The unit, its steps, and the prints of what is there and is written over.
type Planned = (Unit, Vec<Step>, Vec<(Shelf, String)>);

impl Vault {
    /// `wanted` when the person did not leave it out, `went` when an earlier run sent it, and `fills` when that
    /// run or an undo left notes out.
    pub fn of(seen: &Seen, wanted: bool, went: bool, fills: bool) -> Vault {
        match &seen.vault {
            Some(_) if wanted && (fills || seen.unused) => Vault::Fills,
            Some(_) if went => Vault::Went,
            Some(own) => Vault::Own(crate::machines::link::plain(own)),
            None if wanted => Vault::Goes,
            None => Vault::Out,
        }
    }

    /// Whether the notes of this Mac are there once the copy is.
    pub fn comes(&self) -> bool {
        matches!(self, Vault::Goes | Vault::Fills | Vault::Went)
    }

    /// What of it this run sends.
    pub fn planned(
        &self,
        from: &Side,
        there: &mut There,
        journal: Option<&Journal>,
        seen: &Seen,
    ) -> Result<Option<Planned>, Failure> {
        if !matches!(self, Vault::Goes | Vault::Fills) {
            return Ok(None);
        }
        let unit = unit(from)?;
        if *self == Vault::Goes {
            let steps = vec![Step::Place; unit.items.len()];
            return Ok(Some((unit, steps, Vec::new())));
        }
        let shelves: Vec<Shelf> = unit.items.iter().map(|i| i.shelf.clone()).collect();
        let kept = journal.into_iter().flat_map(|j| &j.kept).filter(|k| k.ours);
        let kept: Before = kept.map(|kept| (&kept.shelf, kept)).collect();
        let prints = there.prints(&shelves)?;
        let (steps, over) = filled(&unit, &prints, &kept, &seen.as_made);
        Ok(Some((unit, steps, over)))
    }

    pub fn json(&self) -> Value {
        match self {
            Vault::Out => json!({"state": "out"}),
            Vault::Goes | Vault::Fills => json!({"state": "goes"}),
            Vault::Went => json!({"state": "there"}),
            Vault::Own(at) => json!({"state": "own", "at": at}),
        }
    }
}

/// Every note and file of the vault of `from` that the copy takes: Mesa's and Obsidian's own folders
/// stay, and so does a repository inside it.
fn unit(from: &Side) -> Result<Unit, Failure> {
    let mut unit = Unit::new(KIND, ID, "Vault");
    let mut left = vec![String::new()];
    while let Some(folder) = left.pop() {
        for entry in std::fs::read_dir(from.vault.join(&folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let rel = format!("{folder}{name}");
            if crate::vault::scope::is_internal(&rel) {
                continue;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if !entry.path().join(".git").exists() {
                        left.push(format!("{rel}/"));
                    }
                }
                Ok(kind) if kind.is_file() => unit.file(from, Shelf::Vault(rel), None)?,
                _ => {}
            }
        }
    }
    Ok(unit)
}

/// The steps of `unit` in a vault that is there: each note that it lacks goes, and what Mesa laid out makes
/// room for the Mac's, with the prints of those. What a person changed there stays.
fn filled(
    unit: &Unit,
    prints: &[Option<String>],
    before: &Before,
    as_made: &BTreeMap<String, String>,
) -> (Vec<Step>, Vec<(Shelf, String)>) {
    let mut over = Vec::new();
    let steps = unit.items.iter().zip(prints).map(|(item, print)| {
        let sent = before.get(&item.shelf);
        let Some(print) = print else {
            // One that came whole was removed there.
            return match sent.is_some_and(|k| k.checked) {
                true => Step::Left,
                false => Step::Place,
            };
        };
        let made = matches!(&item.shelf, Shelf::Vault(rel) if as_made.get(rel) == Some(print));
        let sent = sent.is_some_and(|k| k.becomes == *print || k.over.contains(print));
        match (*print == item.becomes, made || sent) {
            (true, _) => Step::There,
            (_, true) => {
                over.push((item.shelf.clone(), print.clone()));
                Step::Renew
            }
            _ => Step::Left,
        }
    });
    (steps.collect(), over)
}

/// After its notes were removed on the machine: the profile there keeps an empty vault, and with
/// `all` gone the history they came in goes too.
pub(super) fn emptied(side: &Side, all: bool) -> Result<(), Failure> {
    if all {
        let history: PathBuf = Path::new(&side.root).join(crate::vault::history::REPOSITORY);
        if history.exists() {
            std::fs::remove_dir_all(&history).map_err(|e| {
                Failure::internal(format!("cannot remove {}: {e}", history.display()))
            })?;
        }
    }
    // Forced, as the folders that are left may no longer read as a vault.
    crate::vault::layout::initialised(&side.vault, true).map(drop)
}
