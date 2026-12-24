//! What a move would do, before it does any of it: the same for `--dry-run` and for the copy.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::item::{Item, Shelf, Unit};
use super::journal::{Journal, Kept};
use super::names::Names;
use super::shelves::lists::{self, List};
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
    /// The copy of an earlier run, and what the target made of it since is the target's.
    Left,
}

type Steps = (Vec<Vec<Step>>, BTreeMap<String, String>);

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
    pub whole: bool,
    pub take: BTreeSet<String>,
    said: Value,
}

/// What to do with `item` when the target has `there` and an earlier run `before`; none when another
/// thing is there.
pub(super) fn step(item: &Item, there: Option<&str>, before: Option<&Kept>) -> Option<Step> {
    let Some(there) = there else {
        return Some(Step::Place);
    };
    let merges = matches!(item.shelf, Shelf::List(list, _) if list.merges());
    let before = before.filter(|b| b.ours);
    match before {
        _ if there == item.becomes => Some(Step::There),
        // One that was cut off before it was checked may have found another thing there.
        Some(before) if before.was == item.was && (before.checked || there == before.becomes) => {
            Some(Step::Left)
        }
        Some(before) if there == before.becomes || before.over.iter().any(|over| over == there) => {
            Some(Step::Renew)
        }
        _ if merges => Some(Step::Place),
        _ => None,
    }
}

/// The names of the projects the person chose, all of them with `--all`.
fn asked(call: &Call, registry: &[Value]) -> Result<Vec<String>, Failure> {
    let given = call.rest("projects");
    match (call.values.given("all"), given.is_empty()) {
        (true, true) if registry.is_empty() => Err(Failure::usage("this profile has no projects")),
        (true, true) => {
            let names = registry.iter().filter_map(|e| e["name"].as_str());
            Ok(names.map(str::to_owned).collect())
        }
        (false, false) => Ok(given.to_vec()),
        _ => {
            let message = "name the projects to move, or pass --all; see mesa projects";
            Err(Failure::usage(message))
        }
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
    let all = projects.iter().flat_map(|p| sort::called(&p.entry));
    all.map(str::to_owned).collect()
}

impl Plan {
    pub fn of(call: &Call) -> Result<Plan, Failure> {
        let from = Side::here(call)?;
        let to = Side::target(call, &from, call.flag("to"), call.values.value("vault"))?;
        side::apart(&from, &to)?;
        let now = crate::shared::state::now_iso();
        let registry: Vec<Value> = lists::all(&from, List::Registry)?.into_values().collect();
        let there = lists::all(&to, List::Registry)?;
        let (projects, clashes) = chosen(&asked(call, &registry)?, &registry, &there)?;
        let records = super::kinds::sessions::records(&from)?;
        let items = super::kinds::notes::inventory(&from)?;
        let others = sort::others(&from, &registry, &projects, &records.0, &items)?;
        let names = Names::new(&names_of(&projects), &others);
        let take = call
            .values
            .values("take")
            .iter()
            .map(|t| (*t).to_owned())
            .collect();
        let own: Vec<String> = projects.iter().map(|p| p.name.clone()).collect();
        let journal = Journal::open(&from, &to.name, &own)?;
        // Once the whole vault went along, the old one is to stay.
        let whole = call.values.given("whole-vault") || journal.as_ref().is_some_and(|j| j.whole);
        let tasks = lists::all(&to, List::Tasks)?;
        // What clashes stays, so what hangs on it, as a bot's sessions do, is sorted again.
        let mut found = BTreeMap::new();
        let (mut sorted, steps) = loop {
            let sorted = match projects.is_empty() {
                true => Sorted::default(),
                false => sort::sorted(&Look {
                    from: &from,
                    to: Some(&to),
                    tasks: &tasks,
                    profile: &to.name,
                    along: false,
                    records: &records,
                    items: &items,
                    projects: &projects,
                    names: &names,
                    take: &take,
                    now: &now,
                    whole,
                    clashes: &found,
                })?,
            };
            let (steps, new) = steps(&to, &sorted, journal.as_ref())?;
            if new.is_empty() {
                break (sorted, steps);
            }
            found.extend(new);
        };
        sorted.clashes.splice(0..0, clashes);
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
            whole,
            take,
            said,
        })
    }

    /// `{from, to, projects, wholeVault, goes, asks, stays, running, clashes, connect, company, notes, move}`.
    pub fn json(&self) -> Value {
        let to = json!({
            "profile": self.to.name,
            "vault": self.to.vault,
            "new": self.to.is_new(),
            // `new`, `missing` or `shared` when that vault is one to be made.
            "vaultFor": self.to.fresh,
            "sharesWith": self.to.shares,
        });
        let projects: Vec<&String> = self.projects.iter().map(|p| &p.name).collect();
        let there = |steps: &Vec<Step>| steps.iter().all(|s| matches!(s, Step::There | Step::Left));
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
            "wholeVault": self.whole,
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

/// The steps of each unit that goes, and the units with an item the target has another version of.
fn steps(to: &Side, sorted: &Sorted, before: Option<&Journal>) -> Result<Steps, Failure> {
    let kept = before.into_iter().flat_map(|j| &j.kept);
    let kept: BTreeMap<&Shelf, &Kept> = kept.map(|kept| (&kept.shelf, kept)).collect();
    let mut shelves = Shelves::of(to);
    let (mut all, mut clashes) = (Vec::new(), BTreeMap::new());
    for unit in &sorted.goes {
        let mut steps = Vec::new();
        for item in &unit.items {
            let there = shelves.print(&item.shelf)?;
            match step(item, there.as_deref(), kept.get(&item.shelf).copied()) {
                Some(step) => steps.push(step),
                None => {
                    let why = format!("there is another {} already", item.shelf.shown());
                    clashes.insert(unit.key(), why);
                }
            }
        }
        all.push(steps);
    }
    Ok((all, clashes))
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
            source: None,
        };
        let kept = |was: &str, becomes: &str, ours| Kept {
            unit: "note:wiki/a.md".into(),
            title: "a".into(),
            shelf: Shelf::Vault("wiki/a.md".into()),
            was: was.into(),
            becomes: becomes.into(),
            ours,
            over: Vec::new(),
            checked: true,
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
            Some(Step::Left)
        );
        assert_eq!(step(&item("2", "2"), Some("x"), Some(&ours)), None);
        // Cut off while it renewed, and before it placed what someone else then put there.
        let mut cut = kept("2", "2", true);
        cut.checked = false;
        cut.over = vec!["1".into()];
        assert_eq!(
            step(&item("2", "2"), Some("1"), Some(&cut)),
            Some(Step::Renew)
        );
        assert_eq!(step(&item("2", "2"), Some("x"), Some(&cut)), None);
        let theirs = kept("1", "1", false);
        assert_eq!(step(&item("2", "2"), Some("1"), Some(&theirs)), None);
    }
}
