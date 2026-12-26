//! A repository's own folder on its way to a machine: the history as it is, the settings without a sign-in,
//! and each worktree's part by itself, as only those of the sessions that go do.

use std::borrow::Cow;
use std::path::Path;

use super::git_config::{Settings, config, signed_out, stays};
use super::taken::{Root, Taken, item};
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns;
use crate::profile::moves::item::{Item, Shelf};
use crate::profile::moves::machine::keys::key_like;
use crate::profile::moves::shelves::home;
use crate::shared::hash::sha256;

/// The item of the file at `path` with its bytes read now and changed by `change`, which gives none to
/// leave them.
pub(in crate::profile::moves::machine) fn changed(
    path: &Path,
    to: String,
    change: impl FnOnce(&[u8]) -> Option<Vec<u8>>,
) -> Result<Option<Item>, Failure> {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Ok(None);
    };
    let Ok(bytes) = std::fs::read(path) else {
        return Ok(None);
    };
    let runs = home::runs(&meta);
    let was = sha256(&bytes) + runs;
    let next = change(&bytes).unwrap_or(bytes);
    Ok(Some(Item {
        shelf: Shelf::Home(to),
        was,
        becomes: sha256(&next) + runs,
        next: Some(next),
        source: Some(path.to_owned()),
    }))
}

/// Why a repository stays whose history is not all its own.
pub(super) const BORROWS: &str = "part of its git history is in another repository";

/// Whether the git folder `git` has objects only by the path of another one.
pub(super) fn borrows(git: &Path) -> bool {
    git.join("objects/info/alternates").exists()
}

/// Whether `own` of a git folder means nothing in a copy: a lock, git's examples, and where it fetched from
/// last. A branch may end as the examples do.
fn unneeded(own: &str) -> bool {
    own.ends_with(".lock")
        || own.starts_with("hooks/") && own.ends_with(".sample")
        || own.rsplit('/').next() == Some("FETCH_HEAD")
}

/// Where in its git folder `rel` of `root` is: that of a submodule, whose name may be any, is in `modules/`. A
/// branch may be called as a part of a git folder too.
fn inside<'a>(root: &Root, rel: &'a str) -> &'a str {
    let mut own = rel;
    for (at, _) in rel.match_indices('/') {
        if own.starts_with("modules/") && is_git(&root.path.join(&rel[..at])) {
            own = &rel[at + 1..];
        }
    }
    own
}

/// Whether `folder` is one that git keeps a repository in.
fn is_git(folder: &Path) -> bool {
    folder.join("HEAD").is_file() && folder.join("objects").is_dir()
}

/// Whether `rel` of a git folder is a file that git itself keeps there. Another may be one that the
/// settings include, with a sign-in in it.
fn of_git(rel: &str) -> bool {
    const FILES: [&str; 10] = [
        "config",
        "config.worktree",
        "description",
        "index",
        "packed-refs",
        "shallow",
        "gitdir",
        "commondir",
        "locked",
        "gc.log",
    ];
    const FOLDERS: [&str; 8] = [
        "refs",
        "logs",
        "hooks",
        "info",
        "reftable",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
    ];
    let mut parts: Vec<&str> = rel.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    let state = name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_');
    state
        || FILES.contains(&name)
        || name.starts_with("sharedindex.")
        || parts.first().is_some_and(|part| FOLDERS.contains(part))
}

/// Adds the repository at `rel` of `root`, or says why it cannot go.
pub(in crate::profile::moves::machine) fn read(
    taken: &mut Taken,
    root: &Root,
    rel: &str,
) -> Result<Result<(), String>, Failure> {
    let git = root.path.join(rel);
    if borrows(&git) {
        return Ok(Err(BORROWS.into()));
    }
    let own = Root {
        path: &git,
        to: &format!("{}/{rel}", root.to),
        map: root.map,
    };
    kept(taken, &own)?;
    // What git needs to know a repository by, though nothing is in them.
    for folder in ["objects", "refs"] {
        taken
            .items
            .extend(item(&git.join(folder), format!("{}/{folder}", own.to))?);
    }
    Ok(Ok(()))
}

/// Adds every file of the git folder `root` but the worktrees' parts: first what names commits, as it is
/// now, and then the commits.
pub(in crate::profile::moves::machine) fn kept(
    taken: &mut Taken,
    root: &Root,
) -> Result<(), Failure> {
    let first = taken.items.len();
    let mut objects = Vec::new();
    let mut folders = vec![String::new()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(root.path.join(&folder))
            .into_iter()
            .flatten()
        {
            let Ok(entry) = entry else { continue };
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let rel = format!("{folder}{name}");
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let rel = format!("{rel}/");
                match inside(root, &rel) {
                    _ if ["worktrees/", "fsmonitor--daemon/"].contains(&rel.as_str()) => {}
                    // A submodule's, which stays (folder.rs).
                    _ if borrows(&root.path.join(&rel)) => {}
                    "objects/" | "lfs/objects/" => objects.push(rel),
                    _ => folders.push(rel),
                }
            } else if kind.is_symlink() {
                taken.link(root, &rel)?;
            } else if kind.is_file() && !unneeded(inside(root, &rel)) {
                named(taken, root, &rel)?;
            }
        }
    }
    taken.items.extend(packed(root));
    let named = taken.items.len();
    while let Some(folder) = objects.pop() {
        for entry in std::fs::read_dir(root.path.join(&folder))
            .into_iter()
            .flatten()
        {
            let Ok(entry) = entry else { continue };
            let rel = format!("{folder}{}", entry.file_name().to_string_lossy());
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                objects.push(format!("{rel}/"));
            } else if kind.is_file()
                && !rel
                    .rsplit('/')
                    .next()
                    .is_some_and(|n| n.starts_with("tmp_"))
            {
                let to = format!("{}/{rel}", root.to);
                taken.items.extend(item(&entry.path(), to)?);
            }
        }
    }
    // They arrive the other way round: a branch is never there without its commits.
    taken.items[first..].rotate_left(named - first);
    Ok(())
}

/// The names git keeps in one file, of branches, tags and what was fetched, each as a file of its own: an
/// older one there would hide it.
fn packed(root: &Root) -> Vec<Item> {
    let all = std::fs::read_to_string(root.path.join("packed-refs")).unwrap_or_default();
    let names = all.lines().filter_map(|line| line.split_once(' '));
    let names =
        names.filter(|(_, name)| name.starts_with("refs/") && !root.path.join(name).exists());
    let item = |(commit, name): (&str, &str)| {
        let text = format!("{commit}\n").into_bytes();
        Item {
            shelf: Shelf::Home(format!("{}/{name}", root.to)),
            was: sha256(&text),
            becomes: sha256(&text),
            next: Some(text),
            source: None,
        }
    };
    names.map(item).collect()
}

/// The text of a git file. One that is no UTF-8 is read a character a byte, as a sign-in may be in it too.
fn read_as(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.into(),
        Err(_) => bytes.iter().map(|b| char::from(*b)).collect(),
    }
}

/// `next` as the bytes of a file that was read from `bytes`.
fn written_as(bytes: &[u8], next: String) -> Vec<u8> {
    if std::str::from_utf8(bytes).is_ok() {
        return next.into_bytes();
    }
    let mut out = Vec::with_capacity(next.len());
    for c in next.chars() {
        match u8::try_from(c) {
            Ok(byte) => out.push(byte),
            Err(_) => out.extend(c.to_string().bytes()),
        }
    }
    out
}

/// A log of git's without the sign-ins in its addresses. A line that may still hold one loses its words; a
/// commit's are in the history as well.
fn log(text: &str) -> String {
    let line = |line: &str| match line.split_once('\t') {
        Some((entry, words)) if !words.starts_with("commit") && stays(words).is_some() => {
            format!("{entry}\t\n")
        }
        _ => line.to_owned(),
    };
    signed_out(text).split_inclusive('\n').map(line).collect()
}

/// Adds the file `rel` of a git folder that is no commit.
fn named(taken: &mut Taken, root: &Root, rel: &str) -> Result<(), Failure> {
    let (path, to) = (root.path.join(rel), format!("{}/{rel}", root.to));
    let name = rel.rsplit('/').next().unwrap_or_default();
    let own = inside(root, rel);
    let of = |folder: &str| own.starts_with(folder);
    let branch = of("refs/") || of("logs/");
    if !branch && !of("hooks/") && key_like(name) {
        let why = "it looks like a sign-in of git's".to_owned();
        taken.stays.push((format!(".git/{rel}"), why));
        return Ok(());
    }
    if !of_git(own) {
        let why = "it is no file of git's own".to_owned();
        taken.stays.push((format!(".git/{rel}"), why));
        return Ok(());
    }
    // This Mac's disk may take `CONFIG` for it.
    let is = |own: &str| name.eq_ignore_ascii_case(own);
    let settings = !branch && (is("config") || is("config.worktree"));
    let (mut hosts, mut stays) = (Vec::new(), Vec::new());
    let mut secret = None;
    let item = changed(&path, to, |bytes| {
        let text = &read_as(bytes);
        let back = |next: String| written_as(bytes, next);
        if settings {
            let next: Settings = config(text, root);
            (hosts, stays) = (next.hosts, next.stays);
            return Some(back(next.text));
        }
        // A worktree's way back to its folder.
        if rel == "gitdir" {
            let there = root.map.path(text.trim())?;
            return Some(format!("{there}\n").into_bytes());
        }
        if of("logs/") {
            return Some(back(log(text)));
        }
        secret = patterns::secret_in(bytes).filter(|_| !branch);
        None
    })?;
    if let Some(kind) = secret {
        taken
            .stays
            .push((format!(".git/{rel}"), format!("{kind} is in it")));
        return Ok(());
    }
    taken.hosts.extend(hosts);
    let named = stays.into_iter();
    taken
        .stays
        .extend(named.map(|(setting, why)| (format!(".git/{rel}: {setting}"), why)));
    taken.items.extend(item);
    Ok(())
}
