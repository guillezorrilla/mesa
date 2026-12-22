//! What a move would do, before it does any of it: the same for `--dry-run` and for the copy.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::item::{Item, Shelf, Unit};
use super::journal::{Journal, Kept};
use super::lists::{self, List};
use super::names::Names;
use super::side::{self, Side};
use super::sort::{self, Look, Project, Sorted};
use super::{company, copy::Shelves};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What the copy does with one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Place,
    /// The original changed since an earlier run put it there.
    Renew,
    /// It is there: put by an earlier run, or the target's own and the same.
    There,
}

pub(super) struct Plan {
    pub from: Side,
    pub to: Side,
    pub now: String,
    pub projects: Vec<Project>,
    pub sorted: Sorted,
    /// For each item of `sorted.goes`, in order.
    pub steps: Vec<Vec<Step>>,
    /// The move this goes on with.
    pub journal: Option<Journal>,
    said: Value,
}

/// What to do with `item` when the target has `there` and an earlier run `before`; none when another
/// thing is there.
fn step(item: &Item, there: Option<&str>, before: Option<&Kept>) -> Option<Step> {
    let Some(there) = there else {
        return Some(Step::Place);
    };
    let merges = matches!(item.shelf, Shelf::List(list, _) if list.merges());
    let before = before.filter(|b| b.ours);
    match before {
        _ if there == item.becomes => Some(Step::There),
        // What the target made of it since is the target's.
        Some(before) if before.was == item.was => Some(Step::There),
        Some(before) if there == before.becomes => Some(Step::Renew),
        _ if merges => Some(Step::Place),
        _ => None,
    }
}

/// Projects that can go, and the others with why.
type Chosen = (Vec<Project>, Vec<(Unit, String)>);

/// The chosen projects, and those the target has another one of.
fn chosen(
    names: &[String],
    registry: &[Value],
    there: &BTreeMap<String, Value>,
) -> Result<Chosen, Failure> {
    let (mut projects, mut clashes) = (Vec::new(), Vec::new());
    for name in names.iter().collect::<BTreeSet<_>>() {
        let Some(entry) = registry.iter().find(|e| e["name"] == name.as_str()) else {
            let message = format!("no project named {name}; see mesa projects");
            return Err(Failure::new("not_found", message));
        };
        let path = entry["path"].as_str().unwrap_or_default();
        let other = there
            .values()
            .find(|e| (e["name"] == name.as_str()) != (e["path"] == path));
        if let Some(other) = other {
            let why = format!("{} is registered there in {}", other["name"], other["path"]);
            clashes.push((Unit::new("project", name, name), why.replace('"', "")));
            continue;
        }
        projects.push(Project {
            name: name.clone(),
            path: path.to_owned(),
            entry: entry.clone(),
        });
    }
    Ok((projects, clashes))
}

fn names_of(projects: &[Project]) -> BTreeSet<String> {
    let of = |p: &Project| {
        let folder = p.path.rsplit('/').find(|part| !part.is_empty());
        let own = [Some(&*p.name), p.entry["label"].as_str(), folder];
        own.into_iter()
            .flatten()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    projects.iter().flat_map(of).collect()
}

impl Plan {
    pub fn of(call: &Call) -> Result<Plan, Failure> {
        let from = Side::here(call)?;
        let to = Side::target(call, call.flag("to"), call.values.value("vault"))?;
        side::apart(&from, &to)?;
        let now = crate::shared::state::now_iso();
        let registry: Vec<Value> = lists::all(&from, List::Registry)?.into_values().collect();
        let there = lists::all(&to, List::Registry)?;
        let (projects, clashes) = chosen(call.rest("projects"), &registry, &there)?;
        let others = sort::others(&from, &registry, &projects)?;
        let names = Names::new(&names_of(&projects), &others);
        let take = call
            .values
            .values("take")
            .iter()
            .map(|t| (*t).to_owned())
            .collect();
        let mut sorted = match projects.is_empty() {
            true => Sorted::default(),
            false => sort::sorted(&Look {
                from: &from,
                to: &to,
                projects: &projects,
                names: &names,
                take: &take,
                now: &now,
            })?,
        };
        sorted.clashes.splice(0..0, clashes);
        let own: Vec<String> = projects.iter().map(|p| p.name.clone()).collect();
        let journal = Journal::open(&from, &to.name, &own)?;
        let steps = steps(&to, &mut sorted, journal.as_ref())?;
        let known = |key: &String| {
            let asked = sorted
                .asks
                .iter()
                .chain(&sorted.stays)
                .chain(&sorted.clashes);
            asked
                .map(|(unit, _)| unit)
                .chain(&sorted.goes)
                .any(|unit| unit.key() == *key)
        };
        if let Some(key) = take.iter().find(|key| !known(key)) {
            let message = format!("--take {key} names nothing that is asked about");
            return Err(Failure::usage(message));
        }
        let said = json!({
            "company": company::said(&to, &projects, &sorted.goes)?,
            "connect": company::connect(&from, &to)?,
        });
        Ok(Plan {
            from,
            to,
            now,
            projects,
            sorted,
            steps,
            journal,
            said,
        })
    }

    /// `{from, to, projects, moves, asks, stays, running, clashes, connect, company, notes, move}`.
    pub fn json(&self) -> Value {
        let to = json!({"profile": self.to.name, "vault": self.to.vault, "new": self.to.is_new()});
        let projects: Vec<&String> = self.projects.iter().map(|p| &p.name).collect();
        let there = |steps: &Vec<Step>| steps.iter().all(|s| *s == Step::There);
        let goes = self
            .sorted
            .goes
            .iter()
            .zip(&self.steps)
            .map(|(unit, steps)| {
                let mut said = unit.json();
                said["there"] = json!(there(steps));
                said
            });
        let running: Vec<Value> = self.sorted.running.iter().map(Unit::json).collect();
        json!({
            "from": self.from.name,
            "to": to,
            "projects": projects,
            "goes": goes.collect::<Vec<_>>(),
            "asks": sort::listed(&self.sorted.asks),
            "stays": sort::listed(&self.sorted.stays),
            "running": running,
            "clashes": sort::listed(&self.sorted.clashes),
            "connect": self.said["connect"],
            "company": self.said["company"],
            "notes": self.sorted.notes,
            "move": self.journal.as_ref().map(|j| &j.id),
        })
    }
}

/// The step of each item that goes. A unit of which the target has another version is a clash and stays
/// whole.
fn steps(
    to: &Side,
    sorted: &mut Sorted,
    before: Option<&Journal>,
) -> Result<Vec<Vec<Step>>, Failure> {
    let kept: BTreeMap<&Shelf, &Kept> = before
        .into_iter()
        .flat_map(|j| &j.kept)
        .map(|kept| (&kept.shelf, kept))
        .collect();
    let mut shelves = Shelves::of(to);
    let (mut all, mut goes) = (Vec::new(), Vec::new());
    for unit in std::mem::take(&mut sorted.goes) {
        let mut steps = Vec::new();
        let mut clash = None;
        for item in &unit.items {
            let there = shelves.print(&item.shelf)?;
            match step(item, there.as_deref(), kept.get(&item.shelf).copied()) {
                Some(step) => steps.push(step),
                None => clash = Some(item.shelf.shown()),
            }
        }
        if let Some(shown) = clash {
            let why = format!("there is another {shown} already");
            sorted.clashes.push((unit, why));
        } else {
            goes.push(unit);
            all.push(steps);
        }
    }
    sorted.goes = goes;
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_never_writes_over_what_the_target_has() {
        let item = |was: &str, becomes: &str| Item {
            shelf: Shelf::Vault("wiki/a.md".into()),
            was: was.into(),
            becomes: becomes.into(),
            next: None,
        };
        let kept = |was: &str, becomes: &str, ours| Kept {
            unit: "note:wiki/a.md".into(),
            title: "a".into(),
            shelf: Shelf::Vault("wiki/a.md".into()),
            was: was.into(),
            becomes: becomes.into(),
            ours,
        };
        assert_eq!(step(&item("1", "1"), None, None), Some(Step::Place));
        assert_eq!(step(&item("1", "1"), Some("1"), None), Some(Step::There));
        assert_eq!(step(&item("1", "1"), Some("x"), None), None);
        let ours = kept("1", "1", true);
        // Only the original changed, only the copy did, and both.
        assert_eq!(
            step(&item("2", "2"), Some("1"), Some(&ours)),
            Some(Step::Renew)
        );
        assert_eq!(
            step(&item("1", "1"), Some("x"), Some(&ours)),
            Some(Step::There)
        );
        assert_eq!(step(&item("2", "2"), Some("x"), Some(&ours)), None);
        let theirs = kept("1", "1", false);
        assert_eq!(step(&item("2", "2"), Some("1"), Some(&theirs)), None);
    }
}
