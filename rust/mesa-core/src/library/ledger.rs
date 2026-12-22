//! What a Mac remembers of a Company library's good versions, so one person can take a change back: a
//! mark that names a Skill, bot or note and an older version of it, and holds no text of its own. Main
//! still has the text that was taken back, so the item is held at the older one until a version that
//! two people made changes it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::library::repo::{Entry, Repo};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ledger {
    /// Each good version, its number and commit.
    versions: Vec<(u32, String)>,
    /// The items held at an older text, each with the commit that has it.
    held: BTreeMap<String, String>,
    /// The texts that were taken back, by item and a commit that has them: one person alone does not
    /// bring one again.
    withdrawn: Vec<(String, String)>,
}

/// What `path` is a part of: a Skill's whole folder, else the file alone.
pub fn item(path: &str) -> &str {
    let skill = path.strip_prefix("skills/").and_then(|p| p.find('/'));
    skill.map_or(path, |end| &path[.."skills/".len() + end])
}

fn of<'a>(tree: &'a [Entry], name: &str) -> Vec<&'a Entry> {
    tree.iter().filter(|e| item(&e.path) == name).collect()
}

/// Whether `now` has a file of the item `name` as `bad` has it and `good` has not, or lacks one so.
fn left(bad: &[Entry], good: &[Entry], now: &[Entry], name: &str) -> bool {
    let [bad, good, now] = [bad, good, now].map(|tree| of(tree, name));
    let at = |tree: &[&Entry], path: &str| tree.iter().find(|e| e.path == path).copied().cloned();
    let mut paths = bad.iter().chain(&good).map(|e| &e.path);
    paths.any(|p| at(&bad, p) != at(&good, p) && at(&now, p) == at(&bad, p))
}

impl Ledger {
    pub fn start(number: u32, commit: &str) -> Ledger {
        Ledger {
            versions: vec![(number, commit.into())],
            ..Ledger::default()
        }
    }

    /// The files of the version at `commit`, with each held item as it is held.
    pub fn files(&self, repo: &Repo, commit: &str) -> Result<Vec<Entry>, String> {
        let mut tree = repo.tree(commit)?;
        for (name, older) in &self.held {
            tree.retain(|e| item(&e.path) != name);
            let older = repo.tree(older)?;
            tree.extend(of(&older, name).into_iter().cloned());
        }
        Ok(tree)
    }

    /// The version `number` at `commit`, which two people made of the one at `last`: an item is held
    /// no longer when nothing of what was taken back is left in it, and a text approved again may be
    /// gone back to.
    pub fn approved(
        mut self,
        repo: &Repo,
        last: &str,
        (number, commit): (u32, &str),
    ) -> Result<Ledger, String> {
        let (before, after) = (repo.tree(last)?, repo.tree(commit)?);
        // An approver sees only what a change does to main: what main still has of a text that was
        // taken back stays away until they change that too.
        for (name, older) in std::mem::take(&mut self.held) {
            let held = repo.tree(&older)?;
            for (_, bad) in self.withdrawn.iter().filter(|(n, _)| *n == name) {
                if left(&repo.tree(bad)?, &held, &after, &name) {
                    self.held.insert(name.clone(), older.clone());
                }
            }
        }
        let mut withdrawn = Vec::new();
        for (name, bad) in self.withdrawn {
            let new = of(&after, &name);
            if new == of(&before, &name) || new != of(&repo.tree(&bad)?, &name) {
                withdrawn.push((name, bad));
            }
        }
        self.withdrawn = withdrawn;
        self.versions.push((number, commit.into()));
        Ok(self)
    }

    /// The version `number`: the one at `last` with `name` as the version `to` had it.
    pub fn taken_back(
        mut self,
        repo: &Repo,
        last: &str,
        number: u32,
        (name, to): (&str, u32),
    ) -> Result<Ledger, String> {
        let older = self.versions.iter().find(|(n, _)| *n == to);
        let older = older.ok_or("it goes back to a version that was not approved")?;
        let older = older.1.clone();
        let now = self.held.get(name).map_or(last, String::as_str).to_owned();
        let tree = repo.tree(&older)?;
        let text = of(&tree, name);
        if text == of(&repo.tree(&now)?, name) {
            return Err("it takes nothing back".into());
        }
        for (_, bad) in self.withdrawn.iter().filter(|(n, _)| n == name) {
            if text == of(&repo.tree(bad)?, name) {
                return Err("it goes back to a text that was itself taken back".into());
            }
        }
        self.withdrawn.push((name.into(), now));
        self.held.insert(name.into(), older);
        self.versions.push((number, last.into()));
        Ok(self)
    }
}
