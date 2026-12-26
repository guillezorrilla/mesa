//! `mesa machines arrive`: the machine's end of a move. It does one thing it is asked for on its stdin
//! (wire.rs), with this user's rights, and never writes over what did not come from this move.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::parts::{held, kept_as, part, swept};
use super::place::place;
use super::remove::remove;
use crate::audit::event::{self, Event};
use crate::audit::records::moved::{self, Moved};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::context;
use crate::profile::moves::copy::Shelves;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::machine::wire::{Ask, Seen};
use crate::profile::moves::shelves::files;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;
use crate::receipts::store;

pub(in crate::profile::moves::machine) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    context::person_only("Taking in what a Mac moves here")?;
    let text = crate::cli::piped::own_stdin();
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
        Ask::Settle { projects } => {
            crate::agents::sign_in::default_agent::settle(call);
            settle(&side()?, &projects)
        }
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
