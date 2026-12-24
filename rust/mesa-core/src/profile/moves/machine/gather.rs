//! What of this Mac a move to a machine takes: each project's folder, each session's chat and worktrees,
//! and which of them needs which.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use super::again::Again;
use super::chats::Chats;
use super::folder::{self, Root, Taken};
use super::paths::Map;
use super::wire::Seen;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns;
use crate::hooks::signals as hooks;
use crate::profile::moves::item::{Item, Shelf, Unit};
use crate::profile::moves::kinds::sessions::Record;
use crate::profile::moves::shelves::home::FOLDER;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Project, Sorted};
use crate::receipts::record_scope::session_projects;
use crate::sessions::record::holders;
use crate::sessions::record::store::GENERAL_PROJECT;

/// The projects the person chose, all of them when they named none.
pub(super) fn chosen(call: &Call, registry: &[Value]) -> Result<Vec<Project>, Failure> {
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
pub(super) struct Gathered<'a> {
    pub from: &'a Side,
    pub map: &'a Map,
    pub projects: &'a [Project],
    pub sorted: Sorted,
    pub needs: BTreeMap<String, Vec<String>>,
    pub folders: BTreeMap<String, Vec<String>>,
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
            let some = super::arrive::some(&taken.large);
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
            let title = format!("{of}: {}", super::arrive::some(&all));
            self.sorted
                .stays
                .push((Unit::new("file", &title, &title), why));
        }
    }

    pub(super) fn projects(&mut self) -> Result<(), Failure> {
        for project in self.projects {
            let key = format!("project:{}", project.name);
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
                    self.take(&mut unit, &project.name, &to, taken);
                    self.sorted.goes.push(unit);
                }
                Err(why) => self.sorted.stays.push((unit, why)),
            }
        }
        Ok(())
    }

    /// Adds to each session that goes its chat, and the worktrees it worked in as units of their own.
    pub(super) fn sessions(
        &mut self,
        records: &[Record],
        chats: &mut Chats,
    ) -> Result<(), Failure> {
        let unfinished = records
            .iter()
            .filter(|r| r.get("endedAt").is_none_or(Value::is_null));
        let unfinished: Vec<Value> = unfinished.cloned().map(Value::Object).collect();
        let live = holders::worktree_holders(&unfinished);
        let paths: Vec<&Path> = self.projects.iter().map(|p| Path::new(&p.path)).collect();
        let mut goes = Vec::new();
        for mut unit in std::mem::take(&mut self.sorted.goes) {
            let record = records.iter().find(|r| r["id"] == unit.id.as_str());
            let Some(record) = record.filter(|_| unit.kind == "session") else {
                goes.push(unit);
                continue;
            };
            let mut needs: Vec<String> = session_projects(record)
                .iter()
                .filter(|name| self.projects.iter().any(|p| p.name == **name))
                .map(|name| format!("project:{name}"))
                .collect();
            let mut why = None;
            for (of, worktree) in holders::held(&Value::Object(record.clone())) {
                let path = worktree["path"].as_str().unwrap_or_default();
                if let Some(id) = live.get(path) {
                    why = Some(format!("its worktree is in use by the session {id}"));
                }
                let there = self
                    .map
                    .rel(path)
                    .filter(|_| Path::new(path).join(".git").is_file());
                let Some(to) = there else { continue };
                let branch = worktree["branch"].as_str().unwrap_or_default();
                let mut tree = Unit::new("worktree", &to, &format!("{of}: {branch}"));
                needs.push(tree.key());
                if goes
                    .iter()
                    .chain(self.sorted.stays.iter().map(|(u, _)| u))
                    .any(|u| u.key() == tree.key())
                {
                    continue;
                }
                let root = Root {
                    path: Path::new(path),
                    to: &to,
                    map: self.map,
                };
                match folder::worktree(&root, &paths)? {
                    Ok(taken) => {
                        self.needs.insert(tree.key(), vec![format!("project:{of}")]);
                        self.take(&mut tree, &format!("{of} ({branch})"), &to, taken);
                        goes.push(tree);
                    }
                    Err(why) => self.sorted.stays.push((tree, why)),
                }
            }
            if let Some(why) = why {
                self.sorted.stays.push((unit, why));
                continue;
            }
            let text = |key: &str| record.get(key).and_then(Value::as_str);
            let project = self
                .projects
                .iter()
                .find(|p| Some(p.name.as_str()) == text("project"));
            let folder =
                crate::sessions::start::launch::folder_of(record, project.map(|p| p.path.as_str()))
                    .ok();
            // One without a project is gone on with in its own folder.
            if text("project") == Some(GENERAL_PROJECT)
                && let Some(folder) = folder.as_deref().filter(|f| Path::new(f).is_dir())
                && let Some(to) = self.map.rel(folder)
            {
                unit.items.push(Item {
                    shelf: Shelf::Home(to),
                    was: FOLDER.into(),
                    becomes: FOLDER.into(),
                    next: None,
                    source: Some(folder.into()),
                });
            }
            let chat = chats.of(record, folder.as_deref(), self.map)?;
            for kind in &chat.found {
                self.careful(&unit, &format!("{kind} is in its chat"));
            }
            if let Some(note) = chat.note {
                self.careful(&unit, note);
            }
            // The record comes last, so a session that is listed there is whole.
            unit.items.splice(0..0, chat.items);
            self.needs.insert(unit.key(), needs);
            goes.push(unit);
        }
        self.sorted.goes = goes;
        Ok(())
    }

    /// The projects and sessions the bots, Automations and tickets are of.
    pub(super) fn related(&mut self) -> Result<(), Failure> {
        let rules = lists::all(self.from, List::Automations)?;
        let bots = lists::all(self.from, List::Bots)?;
        for unit in &self.sorted.goes {
            let id = unit.id.to_lowercase();
            let entry = match unit.kind {
                "automation" => rules.get(&id),
                "bot" => bots.get(&id),
                "tickets" => {
                    self.needs
                        .insert(unit.key(), vec![format!("project:{}", unit.id)]);
                    continue;
                }
                _ => continue,
            };
            let of = |key: &str| Some(format!("{key}:{}", entry?[key].as_str()?));
            let needs = [of("project"), of("session")].into_iter().flatten();
            self.needs.insert(unit.key(), needs.collect());
        }
        Ok(())
    }

    /// Has what the lists and records say name the folders there.
    pub(super) fn renamed(&mut self) {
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

    /// Says what the person should know of the units that go, of which `again` is what happens to each: a
    /// key in what a person wrote, and a project that is ahead there.
    pub(super) fn known(&mut self, again: &[Again], machine: &str) {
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
                    None => std::fs::read(super::sending::source(self.from, item).ok()?).ok(),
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
    pub(super) fn settle(&mut self) {
        loop {
            let going: BTreeSet<String> = self.sorted.goes.iter().map(Unit::key).collect();
            let lacks = |unit: &Unit| {
                let needs = self.needs.get(&unit.key())?;
                needs.iter().find(|need| !going.contains(*need)).cloned()
            };
            let at = self.sorted.goes.iter().enumerate();
            let Some((at, need)) = at.filter_map(|(at, u)| Some((at, lacks(u)?))).next() else {
                return;
            };
            let unit = self.sorted.goes.remove(at);
            let (kind, name) = need.split_once(':').unwrap_or(("", &need));
            self.sorted
                .stays
                .push((unit, format!("the {kind} {name} does not go")));
        }
    }

    /// Has go what is asked about and the person said yes to; what they said yes to `before` may be gone.
    pub(super) fn taken(
        &mut self,
        take: &BTreeSet<String>,
        before: &[String],
    ) -> Result<(), Failure> {
        let asks = std::mem::take(&mut self.sorted.asks);
        let (goes, asks): (Vec<_>, Vec<_>) =
            asks.into_iter().partition(|(u, _)| take.contains(&u.key()));
        let known = |key: &String| goes.iter().any(|(u, _)| u.key() == *key);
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

/// Gives an ended session's record its last reply, which Mesa there else adds at its first look, and the
/// record would read as changed there.
fn last_reply(record: &mut Value, events: &Path) {
    let ended = !record["endedAt"].is_null() && record.get("finalReply").is_none();
    let id = record["id"].as_str().unwrap_or_default();
    if ended && let Some(events) = hooks::read(events, id) {
        record["finalReply"] = hooks::last_reply(&events).unwrap_or(Value::Null);
    }
}

/// What the machine has in the place of `project`.
pub(super) fn clash(project: &Project, map: &Map, seen: &Seen) -> Option<String> {
    let to = map.path(&project.path)?;
    let same = |entry: &&Value| {
        let name = entry["name"].as_str().unwrap_or_default();
        name.eq_ignore_ascii_case(&project.name) || entry["path"] == to.as_str()
    };
    if let Some(other) = seen.projects.iter().find(same) {
        let text = |key: &str| other[key].as_str().unwrap_or_default().to_owned();
        return Some(format!(
            "there is a project {} there already, in {}",
            text("name"),
            text("path")
        ));
    }
    let rel = map.rel(&project.path)?;
    seen.there
        .contains(&rel)
        .then(|| format!("there is a folder {to} there already"))
}
