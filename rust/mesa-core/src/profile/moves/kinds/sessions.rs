//! The sessions of the chosen projects: an ended one goes with its record, every file Mesa keeps of it
//! and its usage readings.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::profile::context::is_session_id;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::shelves::lists::List;
use crate::profile::moves::shelves::usage;
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Look, Sorted, Verdict};
use crate::receipts::record_scope::session_projects;
use crate::sessions::record::store::{self, GENERAL_PROJECT};

/// The folders with a file for each session, named by its id.
const FOLDERS: [&str; 10] = [
    "sessions",
    "sessions/events",
    "sessions/logs",
    "sessions/journals",
    "sessions/costs",
    "sessions/decisions",
    "sessions/runs",
    "sessions/general-runs",
    "review-notes",
    "handoffs",
];

pub(in crate::profile::moves) type Record = Map<String, Value>;

/// Every record that reads, and how many do not.
pub(in crate::profile::moves) fn records(side: &Side) -> Result<(Vec<Record>, usize), Failure> {
    let dir = side.path("sessions");
    store::scan(&dir).ok_or_else(|| {
        let message = format!("{}: the sessions do not read", dir.display());
        Failure::internal(message)
    })
}

/// The files of each session, by the path under the profile's folder.
fn files(side: &Side) -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for folder in FOLDERS {
        for name in names(&side.root.join(folder), true) {
            let id = name.split('.').next().unwrap_or_default();
            let passing = [".lock", ".tmp"].iter().any(|end| name.ends_with(end));
            if is_session_id(id) && !passing {
                let path = format!("{folder}/{name}");
                found.entry(id.to_owned()).or_default().push(path);
            }
        }
    }
    // The files of the share a session was started from.
    for id in names(&side.root.join("shared"), false) {
        if is_session_id(&id) {
            under(side, &format!("shared/{id}"), found.entry(id).or_default());
        }
    }
    found
}

/// The shelves of the files of session `id`.
pub(in crate::profile::moves) fn shelves(side: &Side, id: &str) -> Vec<Shelf> {
    let own = files(side).remove(id).unwrap_or_default();
    own.into_iter().map(Shelf::Profile).collect()
}

/// The files or the folders in `dir`; links are neither.
fn names(dir: &Path, files: bool) -> Vec<String> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let wanted = all.filter(|e| {
        e.file_type()
            .is_ok_and(|t| if files { t.is_file() } else { t.is_dir() })
    });
    let mut names: Vec<String> = wanted
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

fn under(side: &Side, folder: &str, found: &mut Vec<String>) {
    let dir = side.root.join(folder);
    found.extend(names(&dir, true).iter().map(|n| format!("{folder}/{n}")));
    for inner in names(&dir, false) {
        under(side, &format!("{folder}/{inner}"), found);
    }
}

/// What is asked or said of `record`, a session that has ended; none when the chosen projects have
/// nothing to do with it.
fn verdict(look: &Look, sorted: &Sorted, record: &Record, text: &str) -> Option<Verdict> {
    let own = record["project"].as_str().unwrap_or_default();
    let all = session_projects(record);
    let other: Vec<&str> = all
        .iter()
        .map(String::as_str)
        .filter(|p| !look.chosen(p))
        .collect();
    if !look.chosen(own) {
        if all.iter().any(|p| look.chosen(p)) {
            return Some(look.ask(&format!("it works on {}", all.join(" and ")), text));
        }
        if own == GENERAL_PROJECT {
            if look.along {
                return Some(Verdict::Goes);
            }
            let named = look.names.named(text).ours;
            return named
                .then(|| look.ask("it has no project, but mentions one that you move", text));
        }
        // Its project was renamed since: the folder is what stayed the same.
        let folder = [
            &record.get("cwd"),
            &record.get("worktree").map(|w| &w["path"]),
        ];
        let within = |path: &str| {
            let inside =
                |p: &crate::profile::moves::sort::Project| Path::new(path).starts_with(&p.path);
            look.projects.iter().any(inside)
        };
        let moved = folder
            .iter()
            .any(|f| f.and_then(Value::as_str).is_some_and(within));
        return moved.then(|| Verdict::Ask(format!("its folder was the project {own} then")));
    }
    let share = record.get("shared").and_then(|s| s["expiresAt"].as_str());
    if share.is_some_and(|until| until > look.now) {
        let why = "it is shared, and the link is this profile's: remove the share first";
        return Some(Verdict::Stays(why.into()));
    }
    let bot = record.get("bot").and_then(Value::as_str);
    let bot = bot.filter(|bot| !sorted.bots().contains(*bot));
    Some(match (&other[..], bot) {
        ([_, ..], _) => look.ask(&format!("it works on {} too", other.join(" and ")), text),
        (_, Some(bot)) => look.ask(&format!("it belongs to the bot {bot}, which stays"), text),
        _ => Verdict::unless(look.others(text)),
    })
}

pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let (records, spoiled) = look.records;
    let files = files(look.from);
    let mut going: Vec<(Unit, Verdict)> = Vec::new();
    for record in records {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        let id = text("id").unwrap_or_default();
        let title = store::title(&Value::Object(record.clone()), &store::label(record));
        let mut unit = Unit::new("session", id, &title);
        if text("endedAt").is_none() {
            let general = look.along && text("project") == Some(GENERAL_PROJECT);
            if general || session_projects(record).iter().any(|p| look.chosen(p)) {
                sorted.running.push(unit);
            }
            continue;
        }
        let own = files.get(id).map(Vec::as_slice).unwrap_or_default();
        let read = |path: &String| {
            let bytes = std::fs::read(look.from.root.join(path)).unwrap_or_default();
            format!("{path}\n{}\n", String::from_utf8_lossy(&bytes))
        };
        let Some(verdict) = verdict(
            look,
            sorted,
            record,
            &own.iter().map(read).collect::<String>(),
        ) else {
            continue;
        };
        if !matches!(verdict, Verdict::Stays(_)) {
            for path in own {
                let next = (*path == format!("sessions/{id}.json")).then(|| arrives(look, record));
                unit.file(look.from, Shelf::Profile(path.clone()), next)?;
            }
        }
        going.push((unit, verdict));
    }
    let ids = going.iter().map(|(unit, _)| unit.id.clone()).collect();
    let usage = usage::of(look.from, &ids)?;
    for (mut unit, verdict) in going {
        if let Some(entry) = usage.get(&unit.id) {
            unit.entry(List::Usage, &unit.id.clone(), entry, entry);
        }
        sorted.put(look, unit, verdict);
    }
    if *spoiled > 0 {
        let message = format!(
            "{spoiled} session records do not read, so whose they are is not known: they stay"
        );
        sorted.notes.push(message);
    }
    Ok(())
}

/// `record` as the target keeps it: its window would be on that profile's server.
fn arrives(look: &Look, record: &Record) -> Vec<u8> {
    let mut next = Value::Object(record.clone());
    // A resumed alias can share the private transcript without having received a pin itself.
    if crate::sessions::record::privacy::private(&look.from.path("sessions"), record)
        && !record.contains_key("pinContext")
    {
        next["pinContext"] = json!("private");
    }
    next["tmux"]["socket"] = json!(format!("mesa-{}", look.profile));
    format!("{}\n", crate::shared::formats::js_json::pretty(&next)).into_bytes()
}
