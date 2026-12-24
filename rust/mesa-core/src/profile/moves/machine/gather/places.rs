//! Where each project goes on a machine, and which have no place there.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::Gathered;
use crate::profile::moves::key::Key;
use crate::profile::moves::machine::paths::Map;
use crate::profile::moves::machine::wire::Seen;
use crate::profile::moves::sort::Project;

impl Gathered<'_> {
    /// Leaves out the projects whose place the machine has another thing in. Those that are `ours` went before.
    pub(in crate::profile::moves::machine) fn placed(
        &mut self,
        ours: &BTreeSet<&Key>,
        seen: &Seen,
    ) {
        // Two that would be in one folder there: the one that went before has it, else the first that goes.
        let mut places: BTreeMap<String, &str> = BTreeMap::new();
        let went = |project: &&Project| ours.contains(&project.key());
        let (before, new): (Vec<&Project>, Vec<&Project>) = self.projects.iter().partition(went);
        for project in before.into_iter().chain(new) {
            let key = project.key();
            let (Some(to), Some(at)) = (
                self.map.path(&project.path),
                self.sorted.goes.iter().position(|u| u.key() == key),
            ) else {
                continue;
            };
            let other = || {
                Some(format!(
                    "{} would be in the same folder there",
                    places.get(&to)?
                ))
            };
            let why = match ours.contains(&key) {
                true => None,
                false => clash(project, self.map, seen).or_else(other),
            };
            match why {
                Some(why) => {
                    let unit = self.sorted.goes.remove(at);
                    self.sorted.clashes.push((unit, why));
                }
                None => _ = places.insert(to, &project.name),
            }
        }
    }
}

/// What the machine has in the place of `project`.
fn clash(project: &Project, map: &Map, seen: &Seen) -> Option<String> {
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
