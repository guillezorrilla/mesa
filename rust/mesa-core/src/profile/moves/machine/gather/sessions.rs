//! The sessions that go to a machine, each with its chat and the worktrees it worked in.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use super::Gathered;
use crate::cli::output::Failure;
use crate::profile::moves::item::{Item, Shelf, Unit};
use crate::profile::moves::key::Key;
use crate::profile::moves::kinds::sessions::Record;
use crate::profile::moves::machine::chats::Chats;
use crate::profile::moves::machine::folder;
use crate::profile::moves::machine::taken::Root;
use crate::profile::moves::shelves::home::FOLDER;
use crate::receipts::record_scope::session_projects;
use crate::sessions::record::holders;
use crate::sessions::record::store::GENERAL_PROJECT;

impl Gathered<'_> {
    /// Adds to each session that goes its chat, and the worktrees it worked in as units of their own.
    pub(in crate::profile::moves::machine) fn sessions(
        &mut self,
        records: &[Record],
        chats: &mut Chats,
    ) -> Result<(), Failure> {
        let unfinished = records
            .iter()
            .filter(|r| r.get("endedAt").is_none_or(Value::is_null));
        let unfinished: Vec<Value> = unfinished.cloned().map(Value::Object).collect();
        let live = holders::worktree_holders(&unfinished);
        let mut goes = Vec::new();
        for mut unit in std::mem::take(&mut self.sorted.goes) {
            let record = records.iter().find(|r| r["id"] == unit.id.as_str());
            let Some(record) = record.filter(|_| unit.kind == "session") else {
                goes.push(unit);
                continue;
            };
            let mut needs: Vec<Key> = session_projects(record)
                .iter()
                .filter(|name| self.projects.iter().any(|p| p.name == **name))
                .map(|name| Key::project(name))
                .collect();
            let why = self.worktrees(record, &live, &mut goes, &mut needs)?;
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

    /// Adds the worktrees of the session `record` to `goes` and to what it `needs`, and says why it stays when one
    /// is in use by a session that is `live`.
    fn worktrees(
        &mut self,
        record: &Record,
        live: &HashMap<String, String>,
        goes: &mut Vec<Unit>,
        needs: &mut Vec<Key>,
    ) -> Result<Option<String>, Failure> {
        let paths: Vec<&Path> = self.projects.iter().map(|p| Path::new(&p.path)).collect();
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
                    self.needs.insert(tree.key(), vec![Key::project(&of)]);
                    self.take(&mut tree, &format!("{of} ({branch})"), &to, taken);
                    goes.push(tree);
                }
                Err(why) => self.sorted.stays.push((tree, why)),
            }
        }
        Ok(why)
    }
}
