//! `mesa machines arrive`: the machine's end of a move. It does one thing it is asked for on its stdin
//! (wire.rs), with this user's rights, and never writes over what did not come from this move.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::audit::event::{self, Event};
use crate::audit::records::moved::{self, Moved};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::context;
use crate::profile::moves::copy::Shelves;
use crate::profile::moves::ends::working;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::machine::wire::{Ask, Gone, Held, Left, Seen, Sent};
use crate::profile::moves::shelves::lists::{self, Entry, List};
use crate::profile::moves::shelves::{files, home};
use crate::profile::moves::side::Side;
use crate::receipts::store;
use crate::shared::formats::base64url;

pub(in crate::profile::moves::machine) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    context::person_only("Taking in what a Mac moves here")?;
    let text = crate::machines::own_stdin();
    let ask: Ask = serde_json::from_str(&text)
        .map_err(|e| Failure::usage(format!("mesa machines move on a Mac asks this: {e}")))?;
    let side = || Side::here(call);
    let done = match ask {
        Ask::Look { folders, id } => json!(look(call, &folders, id.as_deref())?),
        Ask::Prints { shelves } => json!(prints(&Side::bare(call)?, &shelves)?),
        Ask::Selves { shelves } => json!(selves(&Side::bare(call)?, &shelves)?),
        Ask::Hold {
            id,
            sessions,
            receipts,
        } => {
            let side = side()?;
            files::make_folder(&side.root.join("moves"), 0o700)?;
            let mark = kept_as(&side, &id, "came")?;
            crate::shared::state::written(&mark, b"", 0o600)?;
            hold(&side, sessions, receipts)?
        }
        Ask::Part { name, first, data } => part(&side()?, &name, first, &data)?,
        Ask::Held { name } => json!(held(&side()?, &name)?),
        Ask::Place { items } => place(&side()?, items)?,
        Ask::Settle { projects } => settle(&side()?, &projects),
        Ask::Remove(gone) => json!(remove(&side()?, &gone)?),
    };
    Ok(say_data(call.json, &done, "done"))
}

fn look(call: &Call, folders: &[String], id: Option<&str>) -> Result<Seen, Failure> {
    let home = context::home();
    let filled = |rel: &&String| {
        let path = Path::new(&home).join(rel);
        match std::fs::read_dir(&path) {
            Ok(mut all) => all.next().is_some(),
            Err(_) => std::fs::symlink_metadata(&path).is_ok(),
        }
    };
    let worktrees = |rel: &String| {
        let of = format!("{rel}/.git/worktrees");
        let all = std::fs::read_dir(Path::new(&home).join(&of));
        let all = all.into_iter().flatten().flatten();
        all.map(move |e| {
            let head = std::fs::read_to_string(e.path().join("HEAD")).unwrap_or_default();
            let name = format!("{of}/{}", e.file_name().to_string_lossy());
            (name, head.trim().to_owned())
        })
        .collect::<Vec<_>>()
    };
    let mut seen = Seen {
        root: context::path_of(call, "root"),
        free: free(Path::new(&home))?,
        there: folders.iter().filter(filled).cloned().collect(),
        worktrees: folders.iter().flat_map(worktrees).collect(),
        home,
        ..Seen::default()
    };
    if !Path::new(&context::path_of(call, "config")).exists() {
        return Ok(seen);
    }
    let side = Side::here(call)?;
    seen.vault = Some(side.vault.display().to_string());
    seen.came = id.is_some_and(|id| kept_as(&side, id, "came").is_ok_and(|mark| mark.exists()));
    seen.unused = crate::vault::layout::unused(&side.vault);
    let mut shelves = Shelves::of(&side);
    for name in crate::vault::layout::as_made(&side.vault) {
        if let Some(print) = shelves.print(&Shelf::Vault(name.to_owned()))? {
            seen.as_made.insert(name.to_owned(), print);
        }
    }
    let projects = lists::all(&side, List::Registry)?.into_values();
    seen.projects = projects
        .map(|p| json!({"name": p["name"], "path": p["path"]}))
        .collect();
    seen.tasks = lists::all(&side, List::Tasks)?;
    seen.signed_in = crate::profile::profiles::signed_in(&side.name).map_err(Failure::internal)?;
    Ok(seen)
}

fn free(home: &Path) -> Result<u64, Failure> {
    let unread = || Failure::internal("the free space does not read");
    let path = std::ffi::CString::new(home.as_os_str().as_encoded_bytes()).map_err(|_| unread())?;
    let mut said: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut said) } != 0 {
        return Err(unread());
    }
    // Their widths differ between the systems.
    #[allow(clippy::unnecessary_cast)]
    Ok(said.f_bavail as u64 * said.f_frsize as u64)
}

fn prints(side: &Side, all: &[Shelf]) -> Result<Vec<Option<String>>, Failure> {
    let mut shelves = Shelves::of(side);
    all.iter().map(|shelf| shelves.print(shelf)).collect()
}

/// The print of each entry without whether it is on.
fn selves(side: &Side, all: &[Shelf]) -> Result<Vec<Option<String>>, Failure> {
    let print = |shelf: &Shelf| {
        let Shelf::List(list, key) = shelf else {
            return Ok(None);
        };
        let entry = lists::all(side, *list)?.remove(key);
        Ok(entry.map(|mut entry| {
            if let Some(own) = entry.as_object_mut() {
                own.retain(|key, _| !["paused", "enabled"].contains(&key.as_str()));
            }
            lists::print(*list, &entry)
        }))
    };
    all.iter().map(print).collect()
}

fn hold(side: &Side, sessions: BTreeMap<String, String>, receipts: bool) -> Result<Value, Failure> {
    let files = match receipts {
        true => store::files(&side.vault).unwrap_or_default(),
        false => Vec::new(),
    };
    let ids = files
        .iter()
        .filter_map(|path| store::read(&side.vault, path));
    let new = Moved {
        sessions,
        receipts: ids.map(|receipt| receipt.id).collect(),
    };
    if new.count() > 0 {
        moved::hold(&side.call, &new)?;
    }
    Ok(json!(new.count()))
}

/// Where a file that comes in parts waits.
fn aside(side: &Side, name: &str) -> Result<PathBuf, Failure> {
    kept_as(side, name, "part")
}

fn kept_as(side: &Side, name: &str, kind: &str) -> Result<PathBuf, Failure> {
    let plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_hexdigit());
    match plain {
        true => Ok(side.root.join("moves").join(format!("{name}.{kind}"))),
        false => Err(Failure::usage("a part has a name of its own")),
    }
}

fn decoded(data: &str) -> Result<Vec<u8>, Failure> {
    base64url::from_standard(data).ok_or_else(|| Failure::usage("the bytes do not read"))
}

fn part(side: &Side, name: &str, first: bool, data: &str) -> Result<Value, Failure> {
    use std::os::unix::fs::OpenOptionsExt;
    let path = aside(side, name)?;
    files::make_folder(&side.root.join("moves"), 0o700)?;
    let mut options = std::fs::OpenOptions::new();
    options.create(true).mode(0o600);
    match first {
        true => options.write(true).truncate(true),
        false => options.append(true),
    };
    let bytes = decoded(data)?;
    options
        .open(&path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, &bytes))
        .map_err(|e| Failure::internal(format!("cannot write {}: {e}", path.display())))?;
    Ok(json!(bytes.len()))
}

fn held(side: &Side, name: &str) -> Result<Option<Held>, Failure> {
    let path = aside(side, name)?;
    let Ok(meta) = std::fs::metadata(&path) else {
        return Ok(None);
    };
    Ok(Some(Held {
        size: meta.len(),
        print: files::hashed(&path)?,
    }))
}

/// Removes the parts of files that never came whole.
fn swept(side: &Side) {
    let all = std::fs::read_dir(side.root.join("moves"));
    for entry in all.into_iter().flatten().flatten() {
        if entry.path().extension().is_some_and(|e| e == "part") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Puts each of `items` there, unless it is there already.
fn place(side: &Side, items: Vec<Sent>) -> Result<Value, Failure> {
    let mut shelves = Shelves::of(side);
    let mut entries: BTreeMap<List, Vec<Entry>> = BTreeMap::new();
    for sent in &items {
        let there = shelves.print(&sent.shelf)?;
        let merges = matches!(sent.shelf, Shelf::List(list, _) if list.merges());
        let over = match &there {
            Some(print) if *print == sent.becomes => continue,
            Some(print) if sent.over.contains(print) => true,
            Some(_) if !merges => return Err(files::changed(&sent.shelf)),
            _ => false,
        };
        let aside = sent.part.as_ref().map(|name| aside(side, name));
        let aside = aside.transpose()?;
        // A project's file that came in parts is put there as it is: it may be larger than the memory.
        let whole = aside
            .as_deref()
            .filter(|_| matches!(sent.shelf, Shelf::Home(_)));
        let bytes = match (&sent.data, &aside) {
            (Some(data), _) => decoded(data)?,
            (_, Some(path)) if whole.is_none() => std::fs::read(path)
                .map_err(|e| Failure::internal(format!("cannot read {}: {e}", path.display())))?,
            _ => Vec::new(),
        };
        if let Shelf::List(list, key) = &sent.shelf {
            let entry =
                serde_json::from_slice(&bytes).map_err(|e| Failure::usage(e.to_string()))?;
            let own = entries.entry(*list).or_default();
            own.push((key.clone(), entry, there.filter(|_| over)));
            continue;
        }
        let plain = !sent.becomes.starts_with(home::LINK) && sent.becomes != home::FOLDER;
        let print = sent.becomes.trim_end_matches(home::RUNS);
        let came = match whole {
            Some(path) => files::hashed(path)?,
            None => crate::shared::hash::sha256(&bytes),
        };
        if plain && came != print {
            if let Some(path) = &aside {
                let _ = std::fs::remove_file(path);
            }
            let message = format!("{} did not arrive as it was sent", sent.shelf.shown());
            return Err(Failure::internal(message));
        }
        match &sent.shelf {
            Shelf::Home(_) => {
                let body = whole.map_or(home::Body::Bytes(&bytes), home::Body::File);
                home::lay(side, &sent.shelf, &sent.becomes, body, over)?;
            }
            shelf => files::put(side, shelf, &bytes, 0o600, None, over)?,
        }
        if let Some(path) = aside {
            let _ = std::fs::remove_file(path);
        }
    }
    for (list, entries) in entries {
        lists::put(side, list, entries)?;
    }
    Ok(json!(items.len()))
}

fn settle(side: &Side, projects: &[String]) -> Value {
    swept(side);
    unsafe { libc::sync() };
    for name in projects {
        event::note(
            &side.call,
            Event {
                action: "project.moved_in",
                target: Some(name),
                project: Some(name),
                ..Event::default()
            },
        );
    }
    json!(projects.len())
}

/// What git writes in a repository when someone only looks at it.
pub(in crate::profile::moves::machine) fn passing(path: &str) -> bool {
    let Some((_, own)) = path.rsplit_once("/.git/") else {
        return false;
    };
    let worktree = own
        .strip_prefix("worktrees/")
        .and_then(|own| own.split_once('/'));
    let own = worktree.map_or(own, |(_, own)| own);
    ["index", "FETCH_HEAD", "ORIG_HEAD", "gc.log"].contains(&own)
}

fn remove(side: &Side, gone: &Gone) -> Result<Left, Failure> {
    swept(side);
    let mut shelves = Shelves::of(side);
    let mut goes: Vec<(&Shelf, String)> = Vec::new();
    let (mut stays, mut kept): (Vec<String>, Vec<Shelf>) = (Vec::new(), Vec::new());
    for (shelf, came) in &gone.items {
        let Some(print) = shelves.print(shelf)? else {
            continue;
        };
        let looked = matches!(shelf, Shelf::Home(path) if passing(path));
        match came.contains(&print) || looked {
            true => goes.push((shelf, print)),
            false => {
                stays.push(shelf.shown());
                kept.push(shelf.clone());
            }
        }
    }
    let why = match (gone.each, stays.first()) {
        (true, Some(_)) => Some(format!(
            "{} of its files changed there: {}",
            stays.len(),
            some(&stays)
        )),
        // The name of its record says nothing to a person.
        (false, Some(_)) if gone.unit.starts_with("session:") => {
            Some("it went on or changed there since".to_owned())
        }
        (false, Some(first)) => Some(format!("{first} changed there since")),
        (_, None) => added(gone).or_else(|| used(side, &gone.unit)),
    };
    if why.is_some() && !gone.each {
        return Ok(Left {
            stays: Vec::new(),
            removed: false,
            why,
        });
    }
    let mut entries: BTreeMap<List, Vec<(String, String)>> = BTreeMap::new();
    // What is in a folder goes before it.
    goes.sort_by(|a, b| b.0.cmp(a.0));
    for (shelf, came) in &goes {
        match shelf {
            Shelf::List(list, key) => {
                let own = entries.entry(*list).or_default();
                own.push((key.clone(), came.clone()));
            }
            // One with something in it stays.
            shelf if came == home::FOLDER => {
                let _ = std::fs::remove_dir(files::path(side, shelf)?);
            }
            shelf => files::remove(side, shelf)?,
        }
    }
    for (list, entries) in entries {
        lists::take(side, list, &entries)?;
    }
    for folder in &gone.folders {
        let _ = std::fs::remove_dir(files::path(side, &Shelf::Home(folder.clone()))?);
    }
    if let Some(id) = gone.unit.strip_prefix("session:") {
        let sessions = [(id.to_owned(), String::new())].into();
        let receipts = BTreeSet::new();
        moved::forget(&side.call, &Moved { sessions, receipts })?;
    }
    if gone.unit == crate::profile::moves::machine::vault::UNIT {
        crate::profile::moves::machine::vault::emptied(side, why.is_none())?;
    }
    Ok(Left {
        stays: kept,
        removed: !goes.is_empty(),
        why,
    })
}

/// The first few of `names`.
pub(in crate::profile::moves::machine) fn some(names: &[String]) -> String {
    let more = match names.len() {
        0..=3 => String::new(),
        n => format!(" and {} more", n - 3),
    };
    let first: Vec<&str> = names.iter().take(3).map(String::as_str).collect();
    first.join(", ") + &more
}

/// A file in the unit's folders that did not come with it.
fn added(gone: &Gone) -> Option<String> {
    let came: BTreeSet<&str> = gone
        .items
        .iter()
        .filter_map(|(shelf, _)| match shelf {
            Shelf::Home(path) => Some(path.as_str()),
            _ => None,
        })
        .collect();
    let home = PathBuf::from(context::home());
    let mut left: Vec<String> = gone.folders.clone();
    while let Some(folder) = left.pop() {
        for entry in std::fs::read_dir(home.join(&folder)).into_iter().flatten() {
            let Ok(entry) = entry else { continue };
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                left.push(path);
            } else if !came.contains(path.as_str()) && !passing(&path) {
                return Some(format!("~/{path} is new there"));
            }
        }
    }
    None
}

/// Why `unit` is not to be removed though it is as it came: something there is on it.
fn used(side: &Side, unit: &str) -> Option<String> {
    let Some(name) = unit.strip_prefix("project:") else {
        return working(side, unit);
    };
    let (records, _) = crate::profile::moves::kinds::sessions::records(side).ok()?;
    let on = records.iter().any(|r| {
        crate::receipts::record_scope::session_projects(r)
            .iter()
            .any(|p| p == name)
    });
    on.then(|| "it has sessions there".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_at_a_repository_is_no_change() {
        for path in ["src/tide/.git/index", "tide/.git/worktrees/kelp/index"] {
            assert!(passing(path), "{path}");
        }
        for path in [
            "src/tide/index",
            "tide/.git/refs/heads/index",
            "tide/.git/HEAD",
        ] {
            assert!(!passing(path), "{path}");
        }
    }
}
