//! What of one folder goes to a machine, is asked about or stays, file by file.

use std::collections::BTreeSet;
use std::path::{Component, Path};

use super::keys;
use crate::cli::output::Failure;
use crate::profile::moves::item::{Item, Shelf};
use crate::profile::moves::machine::paths::Map;
use crate::profile::moves::shelves::home;

#[derive(Default)]
pub(in crate::profile::moves::machine) struct Taken {
    pub items: Vec<Item>,
    /// The files that look like keys, by their path in the folder, each with why.
    pub asks: Vec<(String, Item, String)>,
    /// What is left out, by its path in the folder, and why.
    pub stays: Vec<(String, String)>,
    /// What goes though it may hold a key, with the kind.
    pub found: Vec<(String, String)>,
    /// The files that go and are too large to look for keys in.
    pub large: Vec<String>,
    /// The hosts its git remotes are on.
    pub hosts: BTreeSet<String>,
}

/// A folder of this Mac and where it goes under the machine's home folder.
pub(in crate::profile::moves::machine) struct Root<'a> {
    pub path: &'a Path,
    pub to: &'a str,
    pub map: &'a Map,
}

/// The item of the file at `path`, to arrive at `to` as it is; none when it is gone.
pub(in crate::profile::moves::machine) fn item(
    path: &Path,
    to: String,
) -> Result<Option<Item>, Failure> {
    let print = home::print(path)?;
    Ok(print.map(|print| Item {
        shelf: Shelf::Home(to),
        was: print.clone(),
        becomes: print,
        next: None,
        source: Some(path.to_owned()),
    }))
}

/// Whether the link at `rel` in `top` stays inside; the text it has on the machine.
fn link(root: &Root, rel: &str) -> Option<String> {
    let target = std::fs::read_link(root.path.join(rel)).ok()?;
    let text = target.to_str()?;
    if target.is_absolute() {
        let inside = target.starts_with(root.path)
            && !target.components().any(|c| c == Component::ParentDir);
        return inside.then(|| root.map.path(text)).flatten();
    }
    let mut depth = Path::new(rel).components().count() - 1;
    for part in target.components() {
        match part {
            Component::ParentDir => depth = depth.checked_sub(1)?,
            Component::Normal(_) => depth += 1,
            _ => {}
        }
    }
    Some(text.to_owned())
}

impl Taken {
    /// Adds the link at `rel`, or says that it stays.
    pub fn link(&mut self, root: &Root, rel: &str) -> Result<(), Failure> {
        let Some(text) = link(root, rel) else {
            let why = "it is a link that leads out of the folder".to_owned();
            self.stays.push((rel.to_owned(), why));
            return Ok(());
        };
        if let Some(mut item) = item(&root.path.join(rel), format!("{}/{rel}", root.to))? {
            item.becomes = format!("{}{text}", home::LINK);
            self.items.push(item);
        }
        Ok(())
    }

    /// Adds the file or link at `rel`, or asks about one that may hold keys. `tracked` is the repository
    /// that has it and its name there: one that was committed as it is goes with the history anyway.
    pub(super) fn file(
        &mut self,
        root: &Root,
        rel: &str,
        tracked: Option<(&str, &str)>,
    ) -> Result<(), Failure> {
        let path = root.path.join(rel);
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            return Ok(());
        };
        if meta.is_symlink() {
            return self.link(root, rel);
        }
        if !meta.is_file() {
            self.stays
                .push((rel.to_owned(), "it is no plain file".into()));
            return Ok(());
        }
        let Some(item) = item(&path, format!("{}/{rel}", root.to))? else {
            return Ok(());
        };
        let Some(why) = keys::found(&path, rel) else {
            if meta.len() > keys::READ {
                self.large.push(rel.to_owned());
            }
            self.items.push(item);
            return Ok(());
        };
        if tracked.is_some_and(|(cwd, name)| keys::committed(cwd, name, &path)) {
            let why = format!("{why}, and it is in the git history that goes");
            self.found.push((rel.to_owned(), why));
            self.items.push(item);
            return Ok(());
        }
        self.asks.push((rel.to_owned(), item, why));
        Ok(())
    }
}
