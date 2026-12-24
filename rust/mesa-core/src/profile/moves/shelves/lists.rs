//! The lists of a profile that hold entries of many projects: one entry read, put into another
//! profile's list or taken out, each through the module that owns the file.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::files::changed;
use super::{index, settings, tickets, usage};
use crate::cli::output::Failure;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::side::Side;
use crate::shared::state::{Change, change_json};

/// In the order they are placed and removed: a project is registered when all of it is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::profile::moves) enum List {
    Usage,
    /// The lines of the vault's index.md, by the note each links.
    Index,
    Prompts,
    /// A Task with its gates.
    Tasks,
    Automations,
    Bots,
    /// The names of the views a project follows, its tracker and its prompt.
    Tickets,
    /// The views themselves.
    Views,
    /// A section of the config that is not as a new profile has it.
    Settings,
    Registry,
}

/// An entry to put: its key, itself, and the print of the one it may take the place of.
pub(in crate::profile::moves) type Entry = (String, Value, Option<String>);

impl List {
    pub fn name(self) -> &'static str {
        match self {
            List::Usage => "usage of",
            List::Index => "index line of",
            List::Prompts => "saved prompt",
            List::Tasks => "task",
            List::Automations => "automation",
            List::Bots => "bot",
            List::Tickets => "tickets of",
            List::Views => "ticket view",
            List::Settings => "setting",
            List::Registry => "project",
        }
    }

    /// Whether what is there is added to, so nothing of it can clash.
    pub fn merges(self) -> bool {
        matches!(self, List::Usage | List::Index)
    }
}

/// The key of an entry of a list of one kind of thing: its name, case aside, as its owner compares it.
pub(in crate::profile::moves) fn key(entry: &Value) -> String {
    entry["name"].as_str().unwrap_or_default().to_lowercase()
}

fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(all) => {
            let all: BTreeMap<&String, Value> = all.iter().map(|(k, v)| (k, sorted(v))).collect();
            json!(all)
        }
        Value::Array(all) => all.iter().map(sorted).collect(),
        other => other.clone(),
    }
}

/// What changes in a project's entry by itself, or is this profile's alone.
const PASSING: [&str; 4] = ["visits", "visitedAt", "sessionOrder", "approved"];

/// The print of `entry`; a project's without what changes by itself.
pub(in crate::profile::moves) fn print(list: List, entry: &Value) -> String {
    let what = match list {
        List::Registry => {
            let mut own = entry.clone();
            if let Some(own) = own.as_object_mut() {
                own.retain(|key, _| !PASSING.contains(&key.as_str()));
            }
            sorted(&own)
        }
        List::Usage => usage::rows(entry),
        _ => sorted(entry),
    };
    crate::shared::hash::sha256(what.to_string().as_bytes())
}

/// Every entry of `list` by its key; the usage ledger is too large for that (usage.rs).
pub(in crate::profile::moves) fn all(
    side: &Side,
    list: List,
) -> Result<BTreeMap<String, Value>, Failure> {
    let named = |all: Vec<Value>| all.into_iter().map(|e| (key(&e), e)).collect();
    Ok(match list {
        List::Usage => BTreeMap::new(),
        List::Index => index::lines(side)?,
        List::Prompts => named(crate::profile::prompts::list_read(&side.path("prompts"))?),
        List::Tasks => tasks(&side.path("tasks"))?,
        List::Automations => named(crate::automations::rules::rules(&side.path("automations"))?),
        List::Bots => named(crate::bots::store::list(&side.call)?),
        List::Tickets => tickets::all(side)?,
        List::Views => tickets::all_views(side)?,
        List::Settings => settings::all(side)?,
        List::Registry => named(crate::projects::registry::registry_read(
            &side.path("registry"),
        )?),
    })
}

pub(in crate::profile::moves) fn prints(
    side: &Side,
    list: List,
) -> Result<BTreeMap<String, String>, Failure> {
    if list == List::Usage {
        return usage::prints(side);
    }
    let all = all(side, list)?;
    Ok(all
        .iter()
        .map(|(k, v)| (k.clone(), print(list, v)))
        .collect())
}

fn tasks(file: &Path) -> Result<BTreeMap<String, Value>, Failure> {
    let read = crate::tasks::file::read(file);
    let (tasks, gates) = read.unwrap_or_else(|| Err(crate::profile::fresh::unread(file)))?;
    Ok(with_gates(tasks, &gates).collect())
}

/// Each Task by its id, with its gates.
fn with_gates(tasks: Vec<Value>, gates: &[Value]) -> impl Iterator<Item = (String, Value)> {
    tasks.into_iter().map(|task| {
        let id = task["id"].as_str().unwrap_or_default().to_owned();
        let own: Vec<&Value> = gates.iter().filter(|g| g["task"] == task["id"]).collect();
        (id, json!({"task": task, "gates": own}))
    })
}

/// `new` put among the named entries `all`; refused when another entry has a name by now.
fn put_named(list: List, all: &mut Vec<Value>, new: Vec<Entry>) -> Result<(), Failure> {
    for (name, mut entry, over) in new {
        match all.iter().position(|e| key(e) == name) {
            None => all.push(entry),
            Some(at) if over.as_ref() == Some(&print(list, &all[at])) => {
                if list == List::Registry {
                    // Those are the target's own.
                    for part in PASSING {
                        match all[at].get(part) {
                            Some(own) => entry[part] = own.clone(),
                            None => _ = entry.as_object_mut().and_then(|e| e.shift_remove(part)),
                        }
                    }
                }
                all[at] = entry;
            }
            Some(_) => return Err(changed(&Shelf::List(list, name))),
        }
    }
    Ok(())
}

pub(in crate::profile::moves) fn put(
    side: &Side,
    list: List,
    new: Vec<Entry>,
) -> Result<(), Failure> {
    match list {
        List::Usage => usage::put(side, new),
        List::Index => index::put(side, &new),
        List::Tickets => tickets::put(side, new),
        List::Views => tickets::put_views(side, new),
        List::Settings => settings::put(side, new),
        List::Tasks => change_tasks(side, |all| {
            for (id, entry, over) in new {
                match all.get(&id) {
                    Some(there) if over.as_ref() != Some(&print(list, there)) => {
                        return Err(changed(&Shelf::List(list, id)));
                    }
                    _ => _ = all.insert(id, entry),
                }
            }
            Ok(())
        }),
        _ => change_named(side, list, |all| put_named(list, all, new)),
    }
}

/// The entries `gone` names taken out, each only while its print is the one given.
pub(in crate::profile::moves) fn take(
    side: &Side,
    list: List,
    gone: &[(String, String)],
) -> Result<(), Failure> {
    let goes = |key: &str, entry: &Value| {
        gone.iter()
            .any(|(k, was)| k == key && *was == print(list, entry))
    };
    match list {
        List::Usage => usage::take(side, gone),
        List::Index => index::take(side, gone),
        List::Tickets => tickets::take(side, gone),
        List::Views => tickets::take_views(side, gone),
        List::Settings => settings::take(side, gone),
        List::Tasks => change_tasks(side, |all| {
            all.retain(|id, entry| !goes(id, entry));
            Ok(())
        }),
        _ => change_named(side, list, |all| {
            all.retain(|e| !goes(&key(e), e));
            Ok(())
        }),
    }
}

fn change_named(
    side: &Side,
    list: List,
    change: impl FnOnce(&mut Vec<Value>) -> Result<(), Failure>,
) -> Result<(), Failure> {
    match list {
        List::Prompts => {
            let change = |mut all: Vec<Value>| change(&mut all).map(|()| (all, Value::Null));
            crate::profile::prompts::changed(&side.path("prompts"), change).map(drop)
        }
        List::Automations => crate::automations::rules::update(&side.path("automations"), change),
        List::Bots => crate::bots::store::update(&side.call, change),
        List::Registry => {
            crate::projects::registry::change_registry(&side.path("registry"), change)?
        }
        List::Usage | List::Index | List::Tasks | List::Tickets | List::Views | List::Settings => {
            Err(Failure::internal("not a list of named entries"))
        }
    }
}

/// `change` made to the Tasks by their ids. New ones follow those that are there, in their own order.
fn change_tasks(
    side: &Side,
    change: impl FnOnce(&mut serde_json::Map<String, Value>) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let file = side.path("tasks");
    change_json(&file, |current| {
        let Some((tasks, gates)) = crate::tasks::file::valid(current) else {
            return Change::Fail(crate::profile::fresh::unread(&file));
        };
        let mut all = with_gates(tasks, &gates).collect();
        if let Err(failure) = change(&mut all) {
            return Change::Fail(failure);
        }
        let gates = all.values().filter_map(|e| e["gates"].as_array()).flatten();
        let gates: Vec<&Value> = gates.collect();
        let tasks: Vec<&Value> = all.values().map(|e| &e["task"]).collect();
        Change::Next(json!({"tasks": tasks, "gates": gates}), ())
    })
    .unwrap_or_else(|| Err(crate::profile::fresh::unchanged(&file)))
}
