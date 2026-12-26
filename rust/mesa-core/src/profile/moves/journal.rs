//! The journal of a move, `moves/<id>.json` in the profile it was made from: what is to arrive, written
//! before anything does, so a move that was cut off is known for what it placed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::item::Shelf;
use super::key::Key;
use super::shelves::lists::List;
use super::side::Side;
use crate::cli::output::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum State {
    /// Being copied, or cut off while it was.
    Copying,
    /// The copy is checked, and the original is there.
    Copied,
    /// The original is removed.
    Finished,
    /// The copy is removed.
    Undone,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Kept {
    /// `Unit::key` and its title.
    pub unit: Key,
    pub title: String,
    pub shelf: Shelf,
    /// The print of the original, and of what this move puts in the target.
    pub was: String,
    pub becomes: String,
    /// This move put it there; else the target had the same already.
    pub ours: bool,
    /// The prints of the copies of earlier runs that this one takes the place of.
    #[serde(default)]
    pub over: Vec<String>,
    /// The copy was read again and is as it should be. Only then may the original go.
    #[serde(default)]
    pub checked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Journal {
    pub id: String,
    pub to: String,
    pub at: String,
    pub projects: Vec<String>,
    pub state: State,
    /// The whole vault was copied, so the old one stays as it is.
    #[serde(default)]
    pub whole: bool,
    /// What the person took along, by `Unit::key`: a move that was cut off goes on with the same.
    #[serde(default)]
    pub take: Vec<Key>,
    /// What the last finish or undo could not remove; none once the projects are copied again.
    #[serde(default)]
    pub left: Option<Left>,
    /// Set for a move to a machine, whose name `to` is then.
    #[serde(default)]
    pub machine: Option<OnMachine>,
    pub kept: Vec<Kept>,
}

/// What a move to a machine keeps besides.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct OnMachine {
    /// What the person left out: `vault`, `settings`, `sessions`.
    pub without: Vec<String>,
    /// What is to be signed in to again there.
    pub connect: Vec<String>,
    /// The units each unit is of no use without.
    pub needs: BTreeMap<Key, Vec<Key>>,
    /// The folders each unit has for itself, under the home folder there.
    pub folders: BTreeMap<Key, Vec<String>>,
    /// The bots and Automations that were on here when the person went over to the machine.
    pub on: Option<On>,
    /// The ones of those that are still to start there.
    pub waits: On,
    /// What runs the Automations there is still to start.
    pub service: bool,
    /// Those that were there as they came before the first try to start them: that they are on is this
    /// move's doing. With the print of each without whether it is on, to know one that a person changed.
    pub starts: Vec<(Shelf, String)>,
    /// All of those are on there.
    pub used: bool,
    /// An undo began and is not known to have ended: what it removed reads as removed by a person.
    pub undoing: bool,
    /// Notes are missing there that an undo or a copy that was cut off left out: they go one by one.
    pub fills: bool,
    /// What the profile there keeps, so another one under the same name is known. Each has one of its own.
    pub mark: Option<String>,
    /// The machine keeps the receipts that came with the vault out of its Audit log.
    pub held: bool,
    /// What the last copy did, in its order, as a window shows it (machine/progress.rs).
    pub steps: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct On {
    pub bots: BTreeSet<String>,
    pub automations: BTreeSet<String>,
}

impl On {
    /// Where each is, the bots first.
    pub fn shelves(&self) -> Vec<Shelf> {
        let bots = self.bots.iter().map(|name| On::shelf(List::Bots, name));
        let rules = self.automations.iter();
        bots.chain(rules.map(|name| On::shelf(List::Automations, name)))
            .collect()
    }

    pub fn shelf(list: List, name: &str) -> Shelf {
        Shelf::List(list, name.to_lowercase())
    }

    pub fn has(&self, list: List, name: &str) -> bool {
        match list {
            List::Bots => self.bots.contains(name),
            _ => self.automations.contains(name),
        }
    }

    pub fn extend(&mut self, more: &On) {
        self.bots.extend(more.bots.iter().cloned());
        self.automations.extend(more.automations.iter().cloned());
    }

    pub fn retain(&mut self, keep: impl Fn(List, &str) -> bool) {
        self.bots.retain(|name| keep(List::Bots, name));
        self.automations
            .retain(|name| keep(List::Automations, name));
    }
}

/// Which end of a move: the original goes, or the copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum End {
    Finish,
    Undo,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Left {
    pub how: End,
    /// `{key, title, why}` of each.
    pub stays: Vec<Value>,
}

pub(super) fn folder(side: &Side) -> PathBuf {
    side.root.join("moves")
}

impl Journal {
    pub fn new(to: &str, at: &str, projects: Vec<String>) -> Result<Journal, Failure> {
        let id = crate::shared::state::new_uuid()?;
        Ok(Journal {
            id: id[..8].to_owned(),
            to: to.to_owned(),
            at: at.to_owned(),
            projects,
            state: State::Copying,
            whole: false,
            take: Vec::new(),
            left: None,
            machine: None,
            kept: Vec::new(),
        })
    }

    /// The mark in the profile of the machine it went to.
    pub fn mark(&self) -> Option<String> {
        self.machine.as_ref().and_then(|own| own.mark.clone())
    }

    pub fn save(&self, side: &Side) -> Result<(), Failure> {
        let folder = folder(side);
        super::shelves::files::make_folder(&folder, 0o700)?;
        let text = serde_json::to_vec_pretty(self).unwrap_or_default();
        crate::shared::state::written(&folder.join(format!("{}.json", self.id)), &text, 0o600)
    }

    /// Every move made from `side` to a profile, the oldest first.
    pub fn all(side: &Side) -> Result<Vec<Journal>, Failure> {
        let mut all = Journal::every(side)?;
        all.retain(|j| j.machine.is_none());
        Ok(all)
    }

    /// Every move made from `side` to a machine, the oldest first.
    pub fn to_machines(side: &Side) -> Result<Vec<Journal>, Failure> {
        let mut all = Journal::every(side)?;
        all.retain(|j| j.machine.is_some());
        Ok(all)
    }

    /// The move to the machine `name` that was not taken back: there is one, and running it again goes on
    /// with it.
    pub fn to_machine(side: &Side, name: &str) -> Result<Option<Journal>, Failure> {
        let all = Journal::to_machines(side)?.into_iter().rev();
        let mut open = all.filter(|j| matches!(j.state, State::Copying | State::Copied));
        Ok(open.find(|j| j.to == name))
    }

    fn every(side: &Side) -> Result<Vec<Journal>, Failure> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(folder(side))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let read = std::fs::read(&path).ok();
            let journal = read.and_then(|b| serde_json::from_slice::<Journal>(&b).ok());
            found.push(journal.ok_or_else(|| {
                let message = format!("{}: this move does not read", path.display());
                Failure::new("invalid_config", message)
            })?);
        }
        found.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
        Ok(found)
    }

    pub fn find(side: &Side, id: &str) -> Result<Journal, Failure> {
        let mut all = Journal::all(side)?.into_iter();
        all.find(|j| j.id == id).ok_or_else(|| {
            let message = format!("no move {id} from {}; see mesa profile moves", side.name);
            Failure::new("not_found", message)
        })
    }

    /// The move of the same projects to the same profile that is not finished: running it again goes on
    /// with it.
    pub fn open(side: &Side, to: &str, projects: &[String]) -> Result<Option<Journal>, Failure> {
        let mut all = Journal::all(side)?.into_iter();
        Ok(all.find(|j| {
            let open = matches!(j.state, State::Copying | State::Copied);
            open && j.to == to && j.projects == projects
        }))
    }

    /// Whether the whole vault of `side` was copied by any move, so that it is to stay as it is.
    pub fn any_whole(side: &Side) -> Result<bool, Failure> {
        let mut all = Journal::all(side)?.into_iter();
        Ok(all.any(|j| j.whole && j.state != State::Undone))
    }

    pub fn json(&self) -> Value {
        json!({"id": self.id, "to": self.to, "at": self.at, "projects": self.projects,
            "state": self.state, "wholeVault": self.whole, "take": self.take, "left": self.left})
    }
}

/// `f` while no other move from `side` runs.
pub(super) fn alone<T>(side: &Side, f: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    crate::shared::locked::with_file_lock(&side.root.join("moves"), f)?
}
