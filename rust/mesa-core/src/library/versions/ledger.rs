//! What a Mac remembers of a Company library's good versions, so one person can take a change back: a
//! mark that names a Skill, bot or note and an older version of it, and holds no text of its own. Main
//! still has the text that was taken back, so the item is held at the older one until a version that
//! two people made changes it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::library::repo::{Entry, Repo};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ledger {
    versions: Vec<Version>,
    /// The items held at an older text, each with the commit that has it.
    held: BTreeMap<String, String>,
    /// The texts that were taken back, by item and a commit that has them: one person alone does not
    /// bring one again.
    withdrawn: Vec<(String, String)>,
    /// The texts between those and what was gone back to, which one person alone does not bring again
    /// either: the harm may have been in them already.
    passed: Vec<(String, String)>,
    /// The proposals in the good versions, each of which counts once.
    #[serde(default)]
    proposals: Vec<String>,
}

/// A good version, and what was held at an older text in it: its commit has another text of that.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Version {
    number: u32,
    commit: String,
    held: BTreeMap<String, String>,
}

/// What `path` is a part of: a Skill's whole folder, else the file alone.
pub fn item(path: &str) -> &str {
    let skill = path.strip_prefix("skills/").and_then(|p| p.find('/'));
    skill.map_or(path, |end| &path[.."skills/".len() + end])
}

fn of<'a>(tree: &'a [Entry], name: &str) -> Vec<&'a Entry> {
    tree.iter().filter(|e| item(&e.path) == name).collect()
}

/// The texts of the item `name` that `bad` has and `good` has not.
fn texts<'a>(bad: &'a [Entry], good: &[Entry], name: &str) -> Vec<&'a str> {
    let good = of(good, name);
    let bad = of(bad, name).into_iter();
    bad.filter(|e| good.iter().all(|g| g.blob != e.blob))
        .map(|e| e.blob.as_str())
        .collect()
}

/// Whether something of what was taken back is left in the item `name`: a text of `bad` under any
/// name or mode, a file as only `bad` has it, or one of `good` still gone. An item gone as a whole has
/// nothing left.
fn left(bad: &[Entry], good: &[Entry], now: &[Entry], name: &str) -> bool {
    let (texts, now) = (texts(bad, good, name), of(now, name));
    let has = |tree: &[&Entry], path: &str| tree.iter().any(|e| e.path == path);
    let bad = of(bad, name);
    let only_bad = |e: &&Entry| bad.contains(e) && !good.contains(e);
    let gone = |e: &&Entry| !has(&bad, &e.path) && !has(&now, &e.path);
    !now.is_empty()
        && (now
            .iter()
            .any(|e| texts.contains(&e.blob.as_str()) || only_bad(e))
            || of(good, name).iter().any(gone))
}

/// Where a text that was taken back in `name` comes in elsewhere: its approver sees only a new name.
fn moved<'a>(
    bad: &[Entry],
    good: &[Entry],
    (before, after): (&[Entry], &'a [Entry]),
    name: &str,
) -> Option<&'a str> {
    let texts = texts(bad, good, name);
    let new = |e: &&Entry| {
        item(&e.path) != name
            && texts.contains(&e.blob.as_str())
            && !before.iter().any(|b| b.path == e.path && b.blob == e.blob)
    };
    after.iter().find(new).map(|e| e.path.as_str())
}

impl Ledger {
    pub fn start(number: u32, commit: &str) -> Ledger {
        Ledger {
            versions: vec![Version {
                number,
                commit: commit.into(),
                held: BTreeMap::new(),
            }],
            ..Ledger::default()
        }
    }

    /// The commit that has the item `name` as every Mac used it in the version `number`.
    pub fn source(&self, name: &str, number: u32) -> Option<&str> {
        let version = self.versions.iter().find(|v| v.number == number)?;
        Some(version.held.get(name).unwrap_or(&version.commit))
    }

    fn add(&mut self, number: u32, commit: &str) {
        self.versions.push(Version {
            number,
            commit: commit.into(),
            held: self.held.clone(),
        });
    }

    pub fn has(&self, proposal: &str) -> bool {
        self.proposals.iter().any(|p| p == proposal)
    }

    pub fn with(mut self, proposals: Vec<String>) -> Ledger {
        self.proposals.extend(proposals);
        self
    }

    /// The files of the version at `commit`, with each held item as it is held.
    pub fn files(&self, repo: &Repo, commit: &str) -> Result<Vec<Entry>, String> {
        let mut tree = repo.sure_tree(commit)?;
        for (name, older) in &self.held {
            tree.retain(|e| item(&e.path) != name);
            let older = repo.sure_tree(older)?;
            tree.extend(of(&older, name).into_iter().cloned());
        }
        Ok(repo.held(tree))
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
                let bad = repo.tree(bad)?;
                if let Some(path) = moved(&bad, &held, (&before, &after), &name) {
                    return Err(format!("{path} is a text that was taken back in {name}"));
                }
                // Two people put the whole of it in again, and saw it.
                let new = of(&after, &name);
                let touched = new != of(&before, &name);
                let again = touched && new == of(&bad, &name);
                // An approver is not shown what a change does not touch.
                let unseen = !touched && new != of(&held, &name);
                if unseen || (!again && left(&bad, &held, &after, &name)) {
                    self.held.insert(name.clone(), older.clone());
                }
            }
        }
        for list in [&mut self.withdrawn, &mut self.passed] {
            for (name, bad) in std::mem::take(list) {
                let new = of(&after, &name);
                // What is held is still kept away.
                if self.held.contains_key(&name)
                    || new == of(&before, &name)
                    || new != of(&repo.tree(&bad)?, &name)
                {
                    list.push((name, bad));
                }
            }
        }
        self.add(number, commit);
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
        let older = self.source(name, to);
        let older = older.ok_or("it goes back to a version that was not approved")?;
        let older = older.to_owned();
        let now = self.held.get(name).map_or(last, String::as_str).to_owned();
        let tree = repo.tree(&older)?;
        let text = of(&tree, name);
        if text == of(&repo.tree(&now)?, name) {
            return Err("it takes nothing back".into());
        }
        let taken = self.withdrawn.iter().chain(&self.passed);
        for (_, bad) in taken.filter(|(n, _)| n == name) {
            if text == of(&repo.tree(bad)?, name) {
                return Err("it goes back to a text that was itself taken back".into());
            }
        }
        for version in self.versions.iter().filter(|v| v.number > to) {
            let between = version.held.get(name).unwrap_or(&version.commit);
            if text != of(&repo.tree(between)?, name) {
                self.passed.push((name.into(), between.clone()));
            }
        }
        self.withdrawn.push((name.into(), now));
        self.held.insert(name.into(), older);
        self.add(number, last);
        Ok(self)
    }
}
