//! What a move to a machine would do, before it does any of it: the same for `--dry-run` and for the copy.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::again::{Again, Before, Worktrees};
use super::chats::Chats;
use super::gather::{Gathered, chosen, clash};
use super::paths::Map;
use super::there::There;
use super::wire::{Ask, Seen};
use super::{again, settings, skills, vault};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::store::{self, Machine};
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::journal::{Journal, OnMachine};
use crate::profile::moves::kinds;
use crate::profile::moves::names::Names;
use crate::profile::moves::plan::Step;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Look, Project, Sorted};

/// What the person can leave out as a whole.
pub(super) const PARTS: [&str; 3] = ["vault", "settings", "sessions"];
/// What is left free on the machine besides what goes.
const SPARE: u64 = 200 << 20;

/// What becomes of the vault.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Vault {
    /// The person left it out.
    Out,
    Goes,
    /// Note by note, into the vault that is there.
    Fills,
    /// An earlier run of this move sent it.
    Went,
    /// The machine has one of its own, there.
    Own(String),
}

pub(super) struct Plan {
    pub from: Side,
    pub machine: Machine,
    pub there: There,
    pub seen: Seen,
    pub now: String,
    pub projects: Vec<String>,
    /// The vault's unit is the last of those that go, when it goes.
    pub sorted: Sorted,
    /// For each item of `sorted.goes`, in order.
    pub steps: Vec<Vec<Step>>,
    /// What git wrote there when someone looked, and is written over (again.rs).
    pub looked: Vec<(Shelf, String)>,
    pub journal: Option<Journal>,
    pub vault: Vault,
    pub without: Vec<String>,
    pub take: BTreeSet<String>,
    pub needs: BTreeMap<String, Vec<String>>,
    pub folders: BTreeMap<String, Vec<String>>,
    /// `{key, title, why}` of what goes and the person should know something of.
    careful: Vec<Value>,
    pub connect: Vec<String>,
    /// Keeps the changed copies of chats until they are sent.
    _chats: Chats,
}

impl Plan {
    pub fn of(call: &Call) -> Result<Plan, Failure> {
        let machine = store::find(call.arg("name"))?;
        let from = Side::here(call)?;
        let without: Vec<String> = call
            .values
            .values("without")
            .iter()
            .map(|w| (*w).to_owned())
            .collect();
        if let Some(part) = without.iter().find(|w| !PARTS.contains(&w.as_str())) {
            let message = format!("--without {part}: leave out {}", PARTS.join(", "));
            return Err(Failure::usage(message));
        }
        let with = |part: &str| !without.iter().any(|w| w == part);
        let take: BTreeSet<String> = call
            .values
            .values("take")
            .iter()
            .map(|t| (*t).to_owned())
            .collect();
        let mut journal = Journal::to_machine(&from, &machine.name)?;
        let registry: Vec<Value> = lists::all(&from, List::Registry)?.into_values().collect();
        let projects = chosen(call, &registry)?;

        let mut there = There::open(&machine)?;
        let first: Seen = there.ask(&Ask::Look {
            folders: Vec::new(),
            id: journal.as_ref().and_then(Journal::mark),
        })?;
        let mut elsewhere = Vec::new();
        if let Some(journal) = &mut journal {
            if super::ends::made_again(journal, &first) {
                journal.kept.clear();
                // What was on there is not started on this one: it is paused here, so the person turns it on.
                let on = journal.machine.take().and_then(|own| own.on);
                elsewhere = super::ends::elsewhere(on.as_ref());
                journal.machine = Some(OnMachine {
                    on,
                    ..OnMachine::default()
                });
            } else {
                super::ends::not_undoing(journal, &machine.name)?;
            }
        }
        let home = crate::profile::context::home();
        let root = from.root.display().to_string();
        let paths: Vec<&str> = registry.iter().filter_map(|e| e["path"].as_str()).collect();
        let map = Map::new((&home, &first.home), (&root, &first.root), &paths);
        let folders = projects.iter().filter_map(|p| map.rel(&p.path)).collect();
        let seen: Seen = there.ask(&Ask::Look { folders, id: None })?;

        let kept = journal.iter().flat_map(|j| &j.kept).filter(|k| k.ours);
        let ours: BTreeSet<&str> = kept.map(|k| k.unit.as_str()).collect();
        let fills = journal.as_ref().and_then(|j| j.machine.as_ref());
        let fills = fills.is_some_and(|own| own.fills);
        let vault = match &seen.vault {
            Some(_) if with("vault") && (fills || seen.unused) => Vault::Fills,
            _ if ours.contains(vault::UNIT) && seen.vault.is_some() => Vault::Went,
            Some(own) => Vault::Own(crate::machines::link::plain(own)),
            None if with("vault") => Vault::Goes,
            None => Vault::Out,
        };
        let now = crate::shared::state::now_iso();
        let records = match with("sessions") {
            true => kinds::sessions::records(&from)?,
            false => (Vec::new(), 0),
        };
        // A bot's notes go with it where the vault does not.
        let items = match vault {
            Vault::Goes | Vault::Fills | Vault::Went => Vec::new(),
            _ => kinds::notes::inventory(&from)?,
        };
        let names = Names::new(&BTreeSet::new(), &[]);
        let look = Look {
            from: &from,
            to: None,
            tasks: &seen.tasks,
            profile: &machine.profile,
            along: true,
            records: &records,
            items: &items,
            projects: &projects,
            names: &names,
            take: &take,
            now: &now,
            whole: false,
            clashes: &BTreeMap::new(),
        };
        let mut sorted = Sorted::default();
        if with("settings") {
            kinds::bots::sort(&look, &mut sorted)?;
        }
        kinds::sessions::sort(&look, &mut sorted)?;
        if with("settings") {
            kinds::prompts::sort(&look, &mut sorted)?;
            kinds::automations::sort(&look, &mut sorted)?;
            settings::sort(&from, &map, &mut sorted)?;
            skills::sort(&mut sorted)?;
        }
        if with("sessions") {
            kinds::tasks::sort(&look, &mut sorted)?;
        }
        kinds::projects::sort(&look, &mut sorted)?;

        let mut chats = Chats::new()?;
        let mut all = Gathered {
            from: &from,
            map: &map,
            projects: &projects,
            sorted,
            needs: BTreeMap::new(),
            folders: BTreeMap::new(),
            careful: Vec::new(),
            hosts: BTreeSet::new(),
        };
        all.projects()?;
        all.sessions(&records.0, &mut chats)?;
        all.related()?;
        all.taken(&take, journal.as_ref().map_or(&[], |j| &j.take))?;
        let key_of = |project: &Project| format!("project:{}", project.name);
        let went = |project: &&Project| ours.contains(key_of(project).as_str());
        // Two that would be in one folder there: the one that went before has it, else the first that goes.
        let mut places: BTreeMap<String, &str> = BTreeMap::new();
        let (before, new): (Vec<&Project>, Vec<&Project>) = projects.iter().partition(went);
        for project in before.into_iter().chain(new) {
            let key = key_of(project);
            let (Some(to), Some(at)) = (
                map.path(&project.path),
                all.sorted.goes.iter().position(|u| u.key() == key),
            ) else {
                continue;
            };
            let other = || {
                Some(format!(
                    "{} would be in the same folder there",
                    places.get(&to)?
                ))
            };
            let why = match ours.contains(key.as_str()) {
                true => None,
                false => clash(project, &map, &seen).or_else(other),
            };
            match why {
                Some(why) => {
                    let unit = all.sorted.goes.remove(at);
                    all.sorted.clashes.push((unit, why));
                }
                None => _ = places.insert(to, &project.name),
            }
        }
        all.renamed();
        all.settle();
        let found = loop {
            let found = steps(
                &mut there,
                &all.sorted.goes,
                journal.as_ref(),
                (&all.needs, &seen.worktrees),
            )?;
            let clashes: BTreeMap<String, String> = all
                .sorted
                .goes
                .iter()
                .zip(&found)
                .filter_map(|(unit, again)| {
                    let name = again.clash.as_ref()?;
                    Some((unit.key(), format!("there is another {name} there already")))
                })
                .collect();
            if clashes.is_empty() {
                break found;
            }
            let goes = std::mem::take(&mut all.sorted.goes);
            for unit in goes {
                match clashes.get(&unit.key()) {
                    Some(why) => all.sorted.clashes.push((unit, why.clone())),
                    None => all.sorted.goes.push(unit),
                }
            }
            all.settle();
        };
        all.known(&found, &machine.name);
        let Gathered {
            mut sorted,
            needs,
            folders,
            mut careful,
            hosts,
            ..
        } = all;
        careful.extend(elsewhere);
        let looked = found.iter().flat_map(|again| again.looked.clone());
        let mut looked: Vec<(Shelf, String)> = looked.collect();
        let mut steps: Vec<Vec<Step>> = found.into_iter().map(|again| again.steps).collect();
        if vault == Vault::Goes {
            let unit = vault::unit(&from)?;
            steps.push(vec![Step::Place; unit.items.len()]);
            sorted.goes.push(unit);
        }
        if vault == Vault::Fills {
            let unit = vault::unit(&from)?;
            let shelves: Vec<Shelf> = unit.items.iter().map(|i| i.shelf.clone()).collect();
            let kept = journal.iter().flat_map(|j| &j.kept).filter(|k| k.ours);
            let kept: Before = kept.map(|kept| (&kept.shelf, kept)).collect();
            let prints = there.prints(&shelves)?;
            let (own, over) = vault::filled(&unit, &prints, &kept, &seen.as_made);
            steps.push(own);
            looked.extend(over);
            sorted.goes.push(unit);
        }
        let mut connect: Vec<String> = crate::profile::profiles::signed_in(&from.name)
            .map_err(Failure::internal)?
            .into_iter()
            .filter(|name| !seen.signed_in.contains(name))
            .collect();
        connect.extend(hosts.iter().map(|host| format!("git at {host}")));
        Ok(Plan {
            machine,
            there,
            seen,
            now,
            projects: projects.into_iter().map(|p| p.name).collect(),
            sorted,
            steps,
            looked,
            journal,
            vault,
            without,
            take,
            needs,
            folders,
            careful,
            connect,
            _chats: chats,
            from,
        })
    }

    /// How many bytes this run sends.
    pub fn bytes(&self) -> u64 {
        let units = self.sorted.goes.iter().zip(&self.steps);
        units
            .map(|(unit, steps)| size(&self.from, unit, steps))
            .sum()
    }

    pub fn vault_bytes(&self) -> u64 {
        let units = self.sorted.goes.iter().zip(&self.steps);
        let own = units.filter(|(unit, _)| unit.key() == vault::UNIT);
        own.map(|(unit, steps)| size(&self.from, unit, steps)).sum()
    }

    /// Whether it all has room there. The vault takes it twice, as itself and in its history.
    pub fn fits(&self) -> bool {
        self.bytes() + self.vault_bytes() + SPARE <= self.seen.free
    }

    pub fn json(&self) -> Value {
        let there = |steps: &[Step]| steps.iter().all(|s| matches!(s, Step::There | Step::Left));
        let goes: Vec<Value> = self
            .sorted
            .goes
            .iter()
            .zip(&self.steps)
            .map(|(unit, steps)| {
                let mut said = unit.json();
                said["bytes"] = json!(size(&self.from, unit, steps));
                said["there"] = json!(there(steps));
                if let Some(folder) = self.folders.get(&unit.key()).and_then(|f| f.first()) {
                    said["to"] = json!(format!("{}/{folder}", self.seen.home));
                }
                said
            })
            .collect();
        let listed = crate::profile::moves::sort::listed;
        let vault = match &self.vault {
            Vault::Out => json!({"state": "out"}),
            Vault::Goes | Vault::Fills => json!({"state": "goes"}),
            Vault::Went => json!({"state": "there"}),
            Vault::Own(at) => json!({"state": "own", "at": at}),
        };
        let running: Vec<Value> = self.sorted.running.iter().map(Unit::json).collect();
        json!({
            "machine": self.machine.name,
            "profile": self.machine.profile,
            "projects": self.projects,
            "without": self.without,
            "vault": vault,
            "goes": goes,
            "asks": listed(&self.sorted.asks),
            "stays": listed(&self.sorted.stays),
            "running": running,
            "clashes": listed(&self.sorted.clashes),
            "careful": self.careful,
            "connect": self.connect,
            "notes": self.sorted.notes,
            "bytes": self.bytes(),
            "free": self.seen.free,
            "fits": self.fits(),
            "move": self.journal.as_ref().map(|j| &j.id),
        })
    }
}

/// How many bytes of `unit` are to be sent.
fn size(from: &Side, unit: &Unit, steps: &[Step]) -> u64 {
    let sent = unit.items.iter().zip(steps);
    let sent = sent.filter(|(_, step)| matches!(step, Step::Place | Step::Renew));
    sent.map(|(item, _)| match &item.next {
        Some(next) => next.len() as u64,
        None => super::sending::source(from, item)
            .map(std::fs::symlink_metadata)
            .ok()
            .and_then(Result::ok)
            .filter(std::fs::Metadata::is_file)
            .map_or(0, |meta| meta.len()),
    })
    .sum()
}

/// What to do with each unit, for what the machine has of it.
fn steps(
    there: &mut There,
    goes: &[Unit],
    before: Option<&Journal>,
    (needs, worktrees): (&BTreeMap<String, Vec<String>>, &Worktrees),
) -> Result<Vec<Again>, Failure> {
    let kept = before.into_iter().flat_map(|j| &j.kept);
    let kept: Before = kept.map(|kept| (&kept.shelf, kept)).collect();
    let shelves: Vec<Shelf> = goes
        .iter()
        .flat_map(|u| &u.items)
        .map(|i| i.shelf.clone())
        .collect();
    let prints = there.prints(&shelves)?;
    let mut prints = prints.as_slice();
    let of = goes.iter().map(|unit| {
        let (own, rest) = prints.split_at(unit.items.len());
        prints = rest;
        own
    });
    let of: Vec<&[Option<String>]> = of.collect();
    let mut all = again::steps(goes, &of, &kept, needs, worktrees);
    // One that went on there has its own.
    for (unit, again) in goes.iter().zip(&mut all).filter(|(_, again)| !again.behind) {
        let ended: Vec<Shelf> = again::ended(unit, &kept).into_iter().cloned().collect();
        again.open = !ended.is_empty() && there.prints(&ended)?.iter().any(Option::is_some);
    }
    Ok(all)
}
