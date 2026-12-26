//! What a move to a machine would do, before it does any of it: the same for `--dry-run` and for the copy.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::chats::Chats;
use super::gather::{Gathered, chosen};
use super::paths::Map;
use super::there::There;
use super::vault::{self, Vault};
use super::wire::Seen;
use super::{earlier, settings, skills};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::store::{self, Machine};
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::journal::Journal;
use crate::profile::moves::key::Key;
use crate::profile::moves::kinds;
use crate::profile::moves::names::Names;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Look, Sorted};
use crate::profile::moves::step::Step;

/// What the person can leave out as a whole.
pub(super) const PARTS: [&str; 3] = ["vault", "settings", "sessions"];
/// What is left free on the machine besides what goes.
const SPARE: u64 = 200 << 20;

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
    /// How many bytes of each are sent.
    sizes: Vec<u64>,
    /// What git wrote there when someone looked, and is written over (again.rs).
    pub looked: Vec<(Shelf, String)>,
    pub journal: Option<Journal>,
    pub vault: Vault,
    pub without: Vec<String>,
    pub take: BTreeSet<Key>,
    pub needs: BTreeMap<Key, Vec<Key>>,
    pub folders: BTreeMap<Key, Vec<String>>,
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
        let without = left_out(call)?;
        let with = |part: &str| !without.iter().any(|w| w == part);
        let take = call.values.values("take");
        let take: BTreeSet<Key> = take.iter().map(|t| Key::typed(t)).collect();
        let mut journal = Journal::to_machine(&from, &machine.name)?;
        let registry: Vec<Value> = lists::all(&from, List::Registry)?.into_values().collect();
        let projects = chosen(call, &registry)?;

        let mut there = There::open(&machine)?;
        let first = there.look(Vec::new(), journal.as_ref().and_then(Journal::mark))?;
        let elsewhere = match &mut journal {
            Some(journal) => earlier::gone_on(journal, &first, &machine.name)?,
            None => Vec::new(),
        };
        let home = crate::profile::context::home();
        let root = from.root.display().to_string();
        let paths: Vec<&str> = registry.iter().filter_map(|e| e["path"].as_str()).collect();
        let map = Map::new((&home, &first.home), (&root, &first.root), &paths);
        let folders = projects.iter().filter_map(|p| map.rel(&p.path)).collect();
        let seen = there.look(folders, None)?;

        let kept = journal.iter().flat_map(|j| &j.kept).filter(|k| k.ours);
        let ours: BTreeSet<&Key> = kept.map(|k| &k.unit).collect();
        let fills = journal.as_ref().and_then(|j| j.machine.as_ref());
        let fills = fills.is_some_and(|own| own.fills);
        let went = ours.iter().any(|unit| vault::is(unit));
        let vault = Vault::of(&seen, with("vault"), went, fills);
        let now = crate::shared::state::now_iso();
        let records = match with("sessions") {
            true => kinds::sessions::records(&from)?,
            false => (Vec::new(), 0),
        };
        // A bot's notes go with it where the vault does not.
        let items = match vault.comes() {
            true => Vec::new(),
            false => kinds::notes::inventory(&from)?,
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
        let sorted = sorted(&look, &map, with)?;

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
        all.placed(&ours, &seen);
        all.renamed();
        all.settle();
        let found = all.stepped(&mut there, journal.as_ref(), &seen.worktrees)?;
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
        if let Some((unit, own, over)) =
            vault.planned(&from, &mut there, journal.as_ref(), &seen)?
        {
            steps.push(own);
            looked.extend(over);
            sorted.goes.push(unit);
        }
        let sizes = sorted.goes.iter().zip(&steps);
        let sizes = sizes.map(|(unit, steps)| size(&from, unit, steps));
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
            sizes: sizes.collect(),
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
        self.sizes.iter().sum()
    }

    pub fn vault_bytes(&self) -> u64 {
        let units = self.sorted.goes.iter().zip(&self.sizes);
        let own = units.filter(|(unit, _)| vault::is(&unit.key()));
        own.map(|(_, size)| size).sum()
    }

    /// Whether it all has room there. The vault takes it twice, as itself and in its history.
    pub fn fits(&self) -> bool {
        self.bytes() + self.vault_bytes() + SPARE <= self.seen.free
    }

    pub fn json(&self) -> Value {
        let there = |steps: &[Step]| !steps.iter().any(|s| s.sends());
        let goes: Vec<Value> = self
            .sorted
            .goes
            .iter()
            .zip(self.steps.iter().zip(&self.sizes))
            .map(|(unit, (steps, size))| {
                let mut said = unit.json();
                said["bytes"] = json!(size);
                said["there"] = json!(there(steps));
                if let Some(folder) = self.folders.get(&unit.key()).and_then(|f| f.first()) {
                    said["to"] = json!(format!("{}/{folder}", self.seen.home));
                }
                said
            })
            .collect();
        let listed = crate::profile::moves::sort::listed;
        let running: Vec<Value> = self.sorted.running.iter().map(Unit::json).collect();
        json!({
            "machine": self.machine.name,
            "profile": self.machine.profile,
            "projects": self.projects,
            "without": self.without,
            "vault": self.vault.json(),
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

/// The parts the person leaves out.
fn left_out(call: &Call) -> Result<Vec<String>, Failure> {
    let without = call.values.values("without");
    if let Some(part) = without.iter().find(|w| !PARTS.contains(*w)) {
        let message = format!("--without {part}: leave out {}", PARTS.join(", "));
        return Err(Failure::usage(message));
    }
    Ok(without.iter().map(|w| (*w).to_owned()).collect())
}

/// Everything here, sorted: the later ones ask what the earlier ones came to. `with` says which parts go.
fn sorted(look: &Look, map: &Map, with: impl Fn(&str) -> bool) -> Result<Sorted, Failure> {
    let mut sorted = Sorted::default();
    if with("settings") {
        kinds::bots::sort(look, &mut sorted)?;
    }
    kinds::sessions::sort(look, &mut sorted)?;
    if with("settings") {
        kinds::prompts::sort(look, &mut sorted)?;
        kinds::automations::sort(look, &mut sorted)?;
        settings::sort(look.from, map, &mut sorted)?;
        skills::sort(&mut sorted)?;
    }
    if with("sessions") {
        kinds::tasks::sort(look, &mut sorted)?;
    }
    kinds::projects::sort(look, &mut sorted)?;
    Ok(sorted)
}

/// How many bytes of `unit` are to be sent.
fn size(from: &Side, unit: &Unit, steps: &[Step]) -> u64 {
    let sent = unit.items.iter().zip(steps);
    let sent = sent.filter(|(_, step)| step.sends());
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
