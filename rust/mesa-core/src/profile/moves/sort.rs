//! Where everything that has to do with the chosen projects goes: along, to the person to decide, or
//! nowhere. In doubt it is the person's: the target may be a company's.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::item::Unit;
use super::key::Key;
use super::kinds::notes::Listed;
use super::kinds::sessions::Record;
use super::names::Names;
use super::side::Side;
use crate::cli::output::Failure;

/// A project that moves, as the registry has it.
pub(super) struct Project {
    pub name: String,
    pub path: String,
    pub entry: Value,
}

impl Project {
    pub fn key(&self) -> Key {
        Key::project(&self.name)
    }
}

pub(super) struct Look<'a> {
    pub from: &'a Side,
    /// The target; none when it is on a machine.
    pub to: Option<&'a Side>,
    /// The Tasks the target has.
    pub tasks: &'a BTreeMap<String, Value>,
    /// The target's name.
    pub profile: &'a str,
    /// All of it stays the same person's, on their machine: nothing is asked for what it mentions, and
    /// what has no project goes too.
    pub along: bool,
    /// The sessions of `from`, and how many do not read.
    pub records: &'a (Vec<Record>, usize),
    /// Everything in its vault.
    pub items: &'a [Listed],
    pub projects: &'a [Project],
    pub names: &'a Names,
    /// What the person said goes along, by `Unit::key`.
    pub take: &'a BTreeSet<Key>,
    pub now: &'a str,
    /// Everything in the vault goes along, as the person said.
    pub whole: bool,
    /// The units the target has another one of, by `Unit::key`, and which.
    pub clashes: &'a BTreeMap<Key, String>,
}

impl Look<'_> {
    pub fn chosen(&self, name: &str) -> bool {
        self.projects.iter().any(|p| p.name == name)
    }

    /// The other projects that `text` names, in words.
    pub fn others(&self, text: &str) -> Option<String> {
        let named = self.names.named(text).others;
        let named: Vec<String> = named.into_iter().collect();
        (!named.is_empty()).then(|| format!("it also mentions {}", named.join(", ")))
    }

    /// Asks because of `why`, and says so when `text` names another project too.
    pub fn ask(&self, why: &str, text: &str) -> Verdict {
        Verdict::Ask(match self.others(text) {
            Some(more) => format!("{why}; {more}"),
            None => why.to_owned(),
        })
    }
}

pub(super) enum Verdict {
    Goes,
    /// The person decides, and why.
    Ask(String),
    /// It stays, and why.
    Stays(String),
}

impl Verdict {
    /// It goes, unless there is something to ask.
    pub fn unless(why: Option<String>) -> Verdict {
        why.map_or(Verdict::Goes, Verdict::Ask)
    }
}

#[derive(Default)]
pub(super) struct Sorted {
    pub goes: Vec<Unit>,
    pub asks: Vec<(Unit, String)>,
    pub stays: Vec<(Unit, String)>,
    /// Sessions that have not ended.
    pub running: Vec<Unit>,
    /// What the target has already and is another thing.
    pub clashes: Vec<(Unit, String)>,
    /// What the person should know besides.
    pub notes: Vec<String>,
}

impl Sorted {
    pub fn put(&mut self, look: &Look, unit: Unit, verdict: Verdict) {
        let taken = look.along || look.take.contains(&unit.key()) || look.whole && unit.of_vault();
        match verdict {
            Verdict::Ask(why) if !taken => self.asks.push((unit, why)),
            Verdict::Stays(why) => self.stays.push((unit, why)),
            _ => match look.clashes.get(&unit.key()) {
                Some(why) => self.clashes.push((unit, why.clone())),
                None => self.goes.push(unit),
            },
        }
    }

    pub fn has(&self, kind: &str, id: &str) -> bool {
        self.goes.iter().any(|u| u.kind == kind && u.id == id)
    }

    fn ids(&self, kind: &str) -> BTreeSet<String> {
        let own = self.goes.iter().filter(|u| u.kind == kind);
        own.map(|u| u.id.clone()).collect()
    }

    pub fn sessions(&self) -> BTreeSet<String> {
        self.ids("session")
    }

    /// The bots that move, by name.
    pub fn bots(&self) -> BTreeSet<String> {
        self.ids("bot")
    }
}

/// Everything of the chosen projects, sorted. The later ones ask what the earlier ones came to.
pub(super) fn sorted(look: &Look) -> Result<Sorted, Failure> {
    let mut sorted = Sorted::default();
    super::kinds::bots::sort(look, &mut sorted)?;
    super::kinds::sessions::sort(look, &mut sorted)?;
    super::kinds::notes::sort(look, &mut sorted)?;
    super::kinds::receipts::sort(look, &mut sorted)?;
    super::kinds::prompts::sort(look, &mut sorted)?;
    super::kinds::automations::sort(look, &mut sorted)?;
    super::kinds::tasks::sort(look, &mut sorted)?;
    super::kinds::projects::sort(look, &mut sorted)?;
    if look.whole {
        super::kinds::whole::sort(look, &mut sorted)?;
    }
    Ok(sorted)
}

/// What a person may call the project of a registry's `entry`: its name, its label and its folder's name.
pub(super) fn called(entry: &Value) -> impl Iterator<Item = &str> {
    let folder = entry["path"].as_str().unwrap_or_default();
    let folder = folder.rsplit('/').find(|part| !part.is_empty());
    let all = [entry["name"].as_str(), entry["label"].as_str(), folder];
    all.into_iter().flatten()
}

/// Every other project's names: how it is registered, the folder it is in, and any a record or a note
/// says it is of.
pub(super) fn others(
    from: &Side,
    registry: &[Value],
    projects: &[Project],
    records: &[Record],
    items: &[Listed],
) -> Result<Vec<(String, String)>, Failure> {
    let ours: BTreeSet<&str> = projects.iter().map(|p| p.name.as_str()).collect();
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    for entry in registry
        .iter()
        .filter(|e| !ours.contains(e["name"].as_str().unwrap_or("")))
    {
        let name = entry["name"].as_str().unwrap_or_default();
        for own in called(entry) {
            found.insert(own.to_owned(), name.to_owned());
        }
    }
    let mut also = |name: Option<&str>| {
        let general = crate::sessions::record::store::GENERAL_PROJECT;
        if let Some(name) = name.filter(|n| !n.is_empty() && *n != general && !ours.contains(n)) {
            found
                .entry(name.to_owned())
                .or_insert_with(|| name.to_owned());
        }
    };
    for record in records {
        for project in crate::receipts::record_scope::session_projects(record) {
            also(Some(&project));
        }
    }
    for item in items {
        also(item.get("project").and_then(Value::as_str));
    }
    for rule in crate::automations::rules::rules(&from.path("automations"))? {
        also(rule["project"].as_str());
    }
    Ok(found.into_iter().collect())
}

/// What is said of `units`, each with its reason.
pub(super) fn listed(units: &[(Unit, String)]) -> Value {
    let one = |(unit, why): &(Unit, String)| {
        let mut said = unit.json();
        said["why"] = json!(why);
        said
    };
    units.iter().map(one).collect()
}
