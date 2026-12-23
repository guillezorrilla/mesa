//! A person's own copy of a company Skill, on this Mac alone: changed here, used here when they say so, and
//! gone once the library has the same text. It is not in `library/`, which leaving a library removes.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::cli::output::Failure;
use crate::library::host::merges::Stands;
use crate::library::place::{Place, State};
use crate::library::repo::{Entry, Repo};
use crate::library::versions::content::File;
use crate::library::versions::folder::{self, same, unwritten};
use crate::library::versions::ledger::item;
use crate::library::versions::merged;
use crate::library::way::Way;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub name: String,
    /// Whether this Mac uses it in place of the library's.
    pub used: bool,
    /// The number of the proposal it was sent as.
    pub sent: Option<u64>,
    /// How its pull request stood at the last look, where the host approves.
    pub stands: Option<Stands>,
}

pub struct Drafts {
    /// The ones of one library, by its start: another one's Skill of the same name is not theirs.
    dir: PathBuf,
}

/// The library's files of the Skill `name` in the version in use, by their paths in its folder. They come
/// from git and not from the version's folder, which a session on this Mac could write to.
pub fn shared(repo: &Repo, state: &State, name: &str) -> Result<Vec<File>, Failure> {
    let unread = |why: String| unread(name, &why);
    let entries = state
        .ledger
        .files(repo, &state.version.commit)
        .map_err(unread)?;
    in_skill(repo, entries, name)
}

/// The same as the version `number` was approved with, none when there is no such version.
pub fn earlier(repo: &Repo, state: &State, number: u32, name: &str) -> Result<Vec<File>, Failure> {
    let commit = match state.way {
        Way::Signed => state
            .ledger
            .source(&format!("skills/{name}"), number)
            .map(str::to_owned),
        Way::PullRequests => merged::commit(repo, state, number),
    };
    let entries = commit.map_or(Ok(Vec::new()), |commit| repo.sure_tree(&commit));
    in_skill(repo, entries.map_err(|why| unread(name, &why))?, name)
}

fn unread(name: &str, why: &str) -> Failure {
    Failure::internal(format!("the library's {name} does not read: {why}"))
}

/// The files of `tree` in the Skill `name`.
pub fn of_skill(name: &str, tree: &[Entry]) -> Vec<Entry> {
    of_item(&format!("skills/{name}"), tree)
}

/// The files of `tree` in the Skill or bot at `path`.
pub fn of_item(path: &str, tree: &[Entry]) -> Vec<Entry> {
    let all = tree.iter().filter(|e| item(&e.path) == path);
    all.cloned().collect()
}

fn in_skill(repo: &Repo, tree: Vec<Entry>, name: &str) -> Result<Vec<File>, Failure> {
    let folder = format!("skills/{name}");
    let files = repo.files(&of_skill(name, &tree));
    let mut files = files.ok_or_else(|| unread(name, "git has other files under their names"))?;
    for file in &mut files {
        file.path = file.path.split_off(folder.len() + 1);
    }
    Ok(files)
}

impl Drafts {
    pub fn of(place: &Place, state: &State) -> Drafts {
        let start = state.start.get(..12).unwrap_or(&state.start);
        let all = place.dir.with_file_name("library-drafts");
        Drafts {
            dir: all.join(start),
        }
    }

    /// The Skill's folder, which its person edits.
    pub fn text(&self, name: &str) -> PathBuf {
        self.dir.join(name).join("mine")
    }

    /// The library's text it was made from; there and empty for a new Skill.
    pub fn base(&self, name: &str) -> PathBuf {
        self.dir.join(name).join("base")
    }

    /// What this Mac uses: the text as it was when its person said so, and not what is written after.
    pub fn in_use(&self, name: &str) -> PathBuf {
        self.dir.join(name).join("used")
    }

    pub fn all(&self) -> Vec<Draft> {
        let names = folder::names(&self.dir).into_iter();
        names.filter_map(|name| self.find(&name)).collect()
    }

    pub fn find(&self, name: &str) -> Option<Draft> {
        let text = std::fs::read(self.dir.join(name).join("draft.json")).ok()?;
        let draft: Draft = serde_json::from_slice(&text).ok()?;
        (draft.name == name).then_some(draft)
    }

    pub fn save(&self, draft: &Draft) -> Result<(), Failure> {
        let file = self.dir.join(&draft.name).join("draft.json");
        let text = serde_json::to_string(draft).unwrap_or_default();
        crate::shared::state::written(&file, text.as_bytes(), 0o600)
    }

    /// `mine` a draft made from `base`, in place of an older one.
    pub fn put(&self, draft: &Draft, base: &[File], mine: &[File]) -> Result<(), Failure> {
        let id = crate::shared::state::uuid().unwrap_or_default();
        let new = self.dir.join(format!(".new-{id}"));
        let written = folder::write(&new.join("base"), base)
            .and_then(|()| folder::write(&new.join("mine"), mine));
        let placed = written.and_then(|()| {
            self.drop(&draft.name)?;
            std::fs::rename(&new, self.dir.join(&draft.name)).map_err(|e| unwritten(&e))
        });
        if placed.is_err() {
            let _ = std::fs::remove_dir_all(&new);
        }
        placed.and_then(|()| self.save(draft))
    }

    /// `mine`, which was checked, what this Mac uses from now on.
    pub fn uses(&self, draft: &Draft, mine: &[File]) -> Result<(), Failure> {
        let at = self.in_use(&draft.name);
        folder::remove(&at)?;
        folder::unpack(&at, mine)?;
        self.save(draft)
    }

    pub fn drop(&self, name: &str) -> Result<(), Failure> {
        folder::remove(&self.dir.join(name))
    }

    /// Whether the library's text changed since `name` was made from it.
    pub fn behind(&self, name: &str, shared: &[File]) -> Result<bool, Failure> {
        Ok(!same(&folder::read(&self.base(name))?, shared))
    }

    /// Whether `draft` says something its person did not put in use: a session's text, or what was
    /// written into the folder after.
    pub fn unread(&self, draft: &Draft) -> Result<bool, Failure> {
        let used = || folder::read(&self.in_use(&draft.name));
        Ok(!draft.used || !same(&folder::read(&self.text(&draft.name))?, &used()?))
    }

    /// Every one out of use, for a person who leaves the library.
    pub fn pause(&self) -> Result<(), Failure> {
        let used = self.all().into_iter().filter(|d| d.used);
        used.map(|d| Draft { used: false, ..d })
            .try_for_each(|d| self.save(&d))
    }

    /// The drafts after a look that brought the library from `before` to `after`: one whose text is the
    /// library's now is gone, and one whose Skill changed is out of use, as what it was made from may
    /// have been taken back. The names of those.
    pub fn settle(&self, repo: &Repo, before: &State, after: &State) -> Vec<String> {
        let mut paused = Vec::new();
        for draft in self.all() {
            let was = shared(repo, before, &draft.name);
            let now = shared(repo, after, &draft.name);
            let mine = folder::read(&self.text(&draft.name));
            if let (Ok(was), Ok(now)) = (&was, &now) {
                if same(was, now) {
                    continue;
                }
                if mine.is_ok_and(|mine| same(&mine, now)) && self.drop(&draft.name).is_ok() {
                    continue;
                }
            }
            if draft.used {
                let name = draft.name.clone();
                let out = Draft {
                    used: false,
                    ..draft
                };
                // One that cannot be written stays in use, which its notice would deny.
                if self.save(&out).is_ok() {
                    paused.push(name);
                }
            }
        }
        paused
    }
}
