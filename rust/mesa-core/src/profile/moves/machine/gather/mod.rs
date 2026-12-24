//! What of this Mac a move to a machine takes: each project's folder, each session's chat and worktrees,
//! and which of them needs which.

mod places;
mod renamed;
mod sessions;
mod stepped;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns;
use crate::profile::moves::item::Unit;
use crate::profile::moves::key::Key;
use crate::profile::moves::machine::again::Again;
use crate::profile::moves::machine::folder;
use crate::profile::moves::machine::paths::Map;
use crate::profile::moves::machine::taken::{Root, Taken};
use crate::profile::moves::machine::{sending, words};
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Project, Sorted};

/// The projects the person chose, all of them when they named none.
pub(in crate::profile::moves::machine) fn chosen(
    call: &Call,
    registry: &[Value],
) -> Result<Vec<Project>, Failure> {
    let only = call.values.values("only");
    if let Some(name) = only
        .iter()
        .find(|n| registry.iter().all(|e| e["name"] != **n))
    {
        let message = format!("no project named {name}; see mesa projects");
        return Err(Failure::new("not_found", message));
    }
    let text = |entry: &Value, key: &str| entry[key].as_str().unwrap_or_default().to_owned();
    let all = registry.iter().map(|entry| Project {
        name: text(entry, "name"),
        path: text(entry, "path"),
        entry: entry.clone(),
    });
    let nothing = call.values.given("no-projects");
    Ok(all
        .filter(|p| !nothing && (only.is_empty() || only.contains(&p.name.as_str())))
        .collect())
}

/// What is gathered on the way to a plan.
pub(in crate::profile::moves::machine) struct Gathered<'a> {
    pub from: &'a Side,
    pub map: &'a Map,
    pub projects: &'a [Project],
    pub sorted: Sorted,
    pub needs: BTreeMap<Key, Vec<Key>>,
    pub folders: BTreeMap<Key, Vec<String>>,
    pub careful: Vec<Value>,
    pub hosts: BTreeSet<String>,
}

impl Gathered<'_> {
    fn careful(&mut self, unit: &Unit, why: &str) {
        let (key, title) = (unit.key(), &unit.title);
        self.careful
            .push(json!({"key": key, "title": title, "why": why}));
    }

    /// Adds what of a folder goes to `unit`, and says the rest.
    fn take(&mut self, unit: &mut Unit, of: &str, to: &str, taken: Taken) {
        unit.items.extend(taken.items);
        self.folders.insert(unit.key(), vec![to.to_owned()]);
        self.hosts.extend(taken.hosts);
        for (rel, kind) in taken.found {
            self.careful(unit, &format!("{rel}: {kind}"));
        }
        if !taken.large.is_empty() {
            let some = words::some(&taken.large);
            let why = "larger than 16 MB, so Mesa did not look for keys in it";
            self.careful(unit, &format!("{some}: {why}"));
        }
        for (rel, item, why) in taken.asks {
            let title = format!("{of}/{rel}");
            let mut asked = Unit::new("file", &title, &title);
            asked.items.push(item);
            self.needs.insert(asked.key(), vec![unit.key()]);
            self.sorted.asks.push((asked, why));
        }
        // Said together: a project ignores hundreds.
        let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (rel, why) in taken.stays {
            by.entry(why).or_default().push(rel);
        }
        for (why, all) in by {
            let title = format!("{of}: {}", words::some(&all));
            self.sorted
                .stays
                .push((Unit::new("file", &title, &title), why));
        }
    }

    pub(in crate::profile::moves::machine) fn projects(&mut self) -> Result<(), Failure> {
        let mut history = false;
        for project in self.projects {
            let key = project.key();
            let Some(at) = self.sorted.goes.iter().position(|u| u.key() == key) else {
                continue;
            };
            let mut unit = self.sorted.goes.remove(at);
            let path = Path::new(&project.path);
            let holds = Path::new(&self.from.root).starts_with(path);
            let read = match self.map.rel(&project.path) {
                Some(to) if !holds => {
                    let root = Root {
                        path,
                        to: &to,
                        map: self.map,
                    };
                    folder::project(&root)?.map(|taken| (to, taken))
                }
                _ => Err("its folder holds what is Mesa's own".to_owned()),
            };
            match read {
                Ok((to, taken)) => {
                    // Of a repository in the folder too.
                    history |= taken.items.iter().any(
                        |item| matches!(&item.shelf, crate::profile::moves::item::Shelf::Home(to) if to.contains("/.git/")),
                    );
                    self.take(&mut unit, &project.name, &to, taken);
                    self.sorted.goes.push(unit);
                }
                Err(why) => self.sorted.stays.push((unit, why)),
            }
        }
        if history {
            let title = "Git history";
            self.careful
                .push(json!({"key": title, "title": title, "why": words::HISTORY}));
        }
        Ok(())
    }

    /// The projects and sessions the bots, Automations and tickets are of.
    pub(in crate::profile::moves::machine) fn related(&mut self) -> Result<(), Failure> {
        let rules = lists::all(self.from, List::Automations)?;
        let bots = lists::all(self.from, List::Bots)?;
        for unit in &self.sorted.goes {
            let id = unit.id.to_lowercase();
            let entry = match unit.kind {
                "automation" => rules.get(&id),
                "bot" => bots.get(&id),
                "tickets" => {
                    self.needs.insert(unit.key(), vec![Key::project(&unit.id)]);
                    continue;
                }
                _ => continue,
            };
            let of = |key: &str| Some(Key::new(key, entry?[key].as_str()?));
            let needs = [of("project"), of("session")].into_iter().flatten();
            self.needs.insert(unit.key(), needs.collect());
        }
        Ok(())
    }

    /// Says what the person should know of the units that go, of which `again` is what happens to each: a
    /// key in what a person wrote, and a project that is ahead there.
    pub(in crate::profile::moves::machine) fn known(&mut self, again: &[Again], machine: &str) {
        let mut all = Vec::new();
        for (unit, again) in self.sorted.goes.iter().zip(again) {
            let mut say = |why: String| {
                all.push(json!({"key": unit.key(), "title": unit.title, "why": why}));
            };
            if again.behind {
                say(format!(
                    "it is on {machine} already and went on since, so what changed in it here does not go"
                ));
            }
            if again.held {
                say(format!(
                    "a branch in it does not go, as a worktree on {machine} is on that branch and does not go along"
                ));
            }
            if again.old {
                say(format!(
                    "a fetched branch or a tag in it may be missing on {machine}, as an older one there has its place: git fetch --prune there puts that right"
                ));
            }
            if again.open {
                say(format!(
                    "a merge or rebase that ended on this Mac is still open on {machine}: end it there with git merge --quit or git rebase --quit"
                ));
            }
            if ["prompt", "bot", "automation"].contains(&unit.kind) {
                let texts = unit.items.iter().filter_map(|item| match &item.next {
                    Some(next) => Some(next.clone()),
                    None => std::fs::read(sending::source(self.from, item).ok()?).ok(),
                });
                let kinds: BTreeSet<&str> = texts
                    .filter_map(|text| patterns::secret_in(&text))
                    .collect();
                for kind in kinds {
                    say(format!("{kind} is in it"));
                }
            }
        }
        self.careful.extend(all);
    }

    /// Leaves out what needs something that does not go.
    pub(in crate::profile::moves::machine) fn settle(&mut self) {
        loop {
            let going: BTreeSet<Key> = self.sorted.goes.iter().map(Unit::key).collect();
            let lacks = |unit: &Unit| {
                let needs = self.needs.get(&unit.key())?;
                needs.iter().find(|need| !going.contains(*need)).cloned()
            };
            let at = self.sorted.goes.iter().enumerate();
            let Some((at, need)) = at.filter_map(|(at, u)| Some((at, lacks(u)?))).next() else {
                return;
            };
            let unit = self.sorted.goes.remove(at);
            self.sorted.stays.push((
                unit,
                format!("the {} {} does not go", need.kind(), need.id()),
            ));
        }
    }

    /// Has go what is asked about and the person said yes to; what they said yes to `before` may be gone.
    pub(in crate::profile::moves::machine) fn taken(
        &mut self,
        take: &BTreeSet<Key>,
        before: &[Key],
    ) -> Result<(), Failure> {
        let asks = std::mem::take(&mut self.sorted.asks);
        let (goes, asks): (Vec<_>, Vec<_>) =
            asks.into_iter().partition(|(u, _)| take.contains(&u.key()));
        let known = |key: &Key| goes.iter().any(|(u, _)| u.key() == *key);
        if let Some(key) = take.iter().find(|key| !known(key) && !before.contains(key)) {
            let message = format!("--take {key} names nothing that is asked about");
            return Err(Failure::usage(message));
        }
        self.sorted
            .goes
            .extend(goes.into_iter().map(|(unit, _)| unit));
        self.sorted.asks = asks;
        Ok(())
    }
}
