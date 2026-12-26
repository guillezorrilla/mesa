//! What a move is made of: units that go whole or not at all, each of items on a shelf, a file of the
//! profile's folder or vault or an entry of one of its lists.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::key::Key;
use super::shelves::files;
use super::shelves::lists::{self, List};
use super::side::Side;
use crate::cli::output::Failure;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Shelf {
    /// A path under the profile's folder.
    Profile(String),
    /// A path under its vault.
    Vault(String),
    /// A path under the home folder: a project, a worktree or an agent's chat, which only a move to a
    /// machine copies.
    Home(String),
    /// An entry of a list, by its key.
    List(List, String),
}

impl Shelf {
    pub fn of_vault(&self) -> bool {
        matches!(self, Shelf::Vault(_) | Shelf::List(List::Index, _))
    }

    /// Whether it is on a list that checks what is added to it itself.
    pub fn merges(&self) -> bool {
        matches!(self, Shelf::List(list, _) if list.merges())
    }

    pub fn shown(&self) -> String {
        match self {
            Shelf::Profile(path) | Shelf::Vault(path) => path.clone(),
            Shelf::Home(path) => format!("~/{path}"),
            Shelf::List(list, key) => format!("{} {key}", list.name()),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Item {
    pub shelf: Shelf,
    /// The print of the original, and of what is to arrive.
    pub was: String,
    pub becomes: String,
    /// What is to arrive, when it is not the file as it is.
    pub next: Option<Vec<u8>>,
    /// Where the original is, when that is not the same shelf of the source.
    pub source: Option<std::path::PathBuf>,
}

/// One thing a person knows by its name.
#[derive(Clone, Debug)]
pub(super) struct Unit {
    /// `project`, `note`, `import`, `receipt`, `session`, `prompt`, `automation`, `bot`, `tasks`,
    /// `tickets`, or `vault` for what comes along only with the whole vault. To a machine also
    /// `worktree`, `file` (one that looks like keys), `setting` and `skill`.
    pub kind: &'static str,
    pub id: String,
    pub title: String,
    pub items: Vec<Item>,
}

impl Unit {
    pub fn new(kind: &'static str, id: &str, title: &str) -> Unit {
        Unit {
            kind,
            id: id.to_owned(),
            title: title.to_owned(),
            items: Vec::new(),
        }
    }

    /// What `--take` names it by.
    pub fn key(&self) -> Key {
        Key::new(self.kind, &self.id)
    }

    /// Whether all of it is in the vault.
    pub fn of_vault(&self) -> bool {
        !self.items.is_empty() && self.items.iter().all(|item| item.shelf.of_vault())
    }

    pub fn json(&self) -> Value {
        json!({"key": self.key(), "kind": self.kind, "id": self.id, "title": self.title})
    }

    /// Adds the file on `shelf` as it is in `from`, or `next` in its place.
    pub fn file(
        &mut self,
        from: &Side,
        shelf: Shelf,
        next: Option<Vec<u8>>,
    ) -> Result<(), Failure> {
        let was = files::print_at(from, &shelf)?.ok_or_else(|| files::changed(&shelf))?;
        let becomes = match &next {
            Some(next) => crate::shared::hash::sha256(next),
            None => was.clone(),
        };
        self.items.push(Item {
            shelf,
            was,
            becomes,
            next,
            source: None,
        });
        Ok(())
    }

    /// Adds the entry `key` of `list`, `was` in the source, to arrive as `next`.
    pub fn entry(&mut self, list: List, key: &str, was: &Value, next: &Value) {
        self.items.push(Item {
            shelf: Shelf::List(list, key.to_owned()),
            was: lists::print(list, was),
            becomes: lists::print(list, next),
            next: Some(next.to_string().into_bytes()),
            source: None,
        });
    }
}
