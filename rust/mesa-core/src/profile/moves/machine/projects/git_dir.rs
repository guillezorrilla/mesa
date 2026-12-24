//! A repository's own folder on its way to a machine: the history as it is, the settings without a sign-in,
//! and each worktree's part by itself, as only those of the sessions that go do.

use std::borrow::Cow;
use std::path::Path;

use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns;
use crate::profile::moves::item::{Item, Shelf};
use crate::profile::moves::machine::folder::{Root, Taken, item};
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

/// A file that means nothing in a copy: a lock, git's examples, and where it fetched from last.
fn passing(name: &str) -> bool {
    [".lock", ".sample"].iter().any(|end| name.ends_with(end)) || name == "FETCH_HEAD"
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
        || parts.iter().any(|part| FOLDERS.contains(part))
}

/// Adds the repository at `rel` of `root`, or says why it cannot go.
pub(in crate::profile::moves::machine) fn read(
    taken: &mut Taken,
    root: &Root,
    rel: &str,
) -> Result<Result<(), String>, Failure> {
    let git = root.path.join(rel);
    if git.join("objects/info/alternates").exists() {
        return Ok(Err(
            "part of its git history is in another repository".into()
        ));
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
                match rel.as_str() {
                    "worktrees" | "fsmonitor--daemon" => {}
                    "objects" | "lfs" => objects.push(format!("{rel}/")),
                    _ if name == "objects" && rel.starts_with("modules/") => {
                        objects.push(format!("{rel}/"));
                    }
                    _ => folders.push(format!("{rel}/")),
                }
            } else if kind.is_symlink() {
                taken.link(root, &rel)?;
            } else if kind.is_file() && !passing(&name) {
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

/// Adds the file `rel` of a git folder that is no commit.
fn named(taken: &mut Taken, root: &Root, rel: &str) -> Result<(), Failure> {
    let (path, to) = (root.path.join(rel), format!("{}/{rel}", root.to));
    let name = rel.rsplit('/').next().unwrap_or_default();
    let of = |folder: &str| rel.starts_with(folder) || rel.contains(&format!("/{folder}"));
    let branch = of("refs/") || of("logs/");
    if !branch && !of("hooks/") && key_like(name) {
        let why = "it looks like a sign-in of git's".to_owned();
        taken.stays.push((format!(".git/{rel}"), why));
        return Ok(());
    }
    if !of_git(rel) {
        let why = "it is no file of git's own".to_owned();
        taken.stays.push((format!(".git/{rel}"), why));
        return Ok(());
    }
    let settings = !branch && ["config", "config.worktree"].contains(&name);
    let mut hosts = Vec::new();
    let mut secret = None;
    let item = changed(&path, to, |bytes| {
        let text = &read_as(bytes);
        let back = |next: String| written_as(bytes, next);
        if settings {
            let (next, found) = config(text, root);
            hosts = found;
            return Some(back(next));
        }
        // A worktree's way back to its folder.
        if rel == "gitdir" {
            let there = root.map.path(text.trim())?;
            return Some(format!("{there}\n").into_bytes());
        }
        if of("logs/") {
            return Some(back(signed_out(text)));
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
    taken.items.extend(item);
    Ok(())
}

/// `text` without the name and password in each address; the user of an SSH address is no secret.
fn signed_out(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        out.push_str(before);
        let end = after
            .find(|c: char| c == '/' || c == '"' || c.is_ascii_whitespace())
            .unwrap_or(after.len());
        rest = after;
        if let Some(user) = after[..end].rfind('@') {
            let ssh = before.ends_with("ssh://") && !after[..user].contains(':');
            if !ssh {
                rest = &after[user + 1..];
            }
        }
    }
    out + rest
}

/// The host of a remote's address, `https://host/path` or `git@host:path`.
fn host(url: &str) -> Option<&str> {
    let after = match url.split_once("://") {
        Some((_, after)) => after.split('/').next()?,
        None => {
            url.split_once(':')
                .filter(|(host, _)| !host.contains('/'))?
                .0
        }
    };
    let host = after.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then_some(host)
}

/// A repository's settings without what signs in, its paths as the machine has them, and the hosts of its
/// remotes.
fn config(text: &str, root: &Root) -> (String, Vec<String>) {
    /// Keys that hold a sign-in, or run a program of this Mac to get one.
    const KEYS: [&str; 9] = [
        "extraheader",
        "cookiefile",
        "sslkey",
        "sslcert",
        "pass",
        "helper",
        "sshcommand",
        "password",
        "token",
    ];
    let (mut out, mut hosts) = (String::new(), Vec::new());
    let (mut section, mut goes_on, mut dropped) = (String::new(), false, false);
    for line in text.split_inclusive('\n') {
        let own = line.trim();
        // A sign-in that was only commented out.
        if !goes_on && own.starts_with(['#', ';']) {
            continue;
        }
        if !goes_on {
            if own.starts_with('[') {
                section = own.to_lowercase();
            }
            let key = own.split(['=', ' ', '\t']).next().unwrap_or_default();
            // A key may follow its section on the same line.
            let inline = section
                .rsplit(']')
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            let key = match own.starts_with('[') {
                true => inline
                    .split(['=', ' '])
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                false => key.to_lowercase(),
            };
            dropped = section.starts_with("[credential") || KEYS.iter().any(|k| key.ends_with(k));
        }
        goes_on = own.ends_with('\\');
        if dropped {
            continue;
        }
        let line = signed_out(line);
        if patterns::secret_in(line.as_bytes()).is_some() {
            dropped = true;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            out.push_str(&line);
            continue;
        };
        let value = value.trim();
        // A proxy's address may have no scheme.
        if key.trim().to_lowercase().ends_with("proxy")
            && let Some((_, host)) = value.rsplit_once('@').filter(|_| !value.contains("://"))
        {
            out.push_str(&format!("{key}= {}\n", host.trim_end_matches('"')));
            continue;
        }
        if section.starts_with("[remote") && key.trim().eq_ignore_ascii_case("url") {
            hosts.extend(host(value).map(str::to_owned));
        }
        match root.map.path(value) {
            Some(there) => out.push_str(&format!("{key}= {there}\n")),
            None => out.push_str(&line),
        }
    }
    (out, hosts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::moves::machine::paths::Map;

    #[test]
    fn a_repositorys_settings_go_without_a_sign_in() {
        let map = Map::new(
            ("/Users/otter", "/home/otter"),
            ("/Users/otter/.mesa/a", "/home/otter/.mesa/a"),
            &[],
        );
        let root = Root {
            path: Path::new("/"),
            to: "",
            map: &map,
        };
        let text = concat!(
            "[core]\n\tbare = false\n\thooksPath = /Users/otter/hooks\n",
            "[credential \"https://code.example\"]\n\thelper = store\n\tusername = otter\n",
            "[http \"https://code.example/\"]\n\textraheader = AUTHORIZATION: basic c2VjcmV0\n",
            "[remote \"origin\"]\n\turl = https://otter:pass-word@code.example/tide/pool.git\n",
            "\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
            "[remote \"two\"]\n\turl = git@forge.example:tide/pool.git\n",
            "[url \"https://tok-en@code.example/\"]\n\tinsteadOf = tide:\n",
        );
        let (next, hosts) = config(text, &root);
        assert_eq!(hosts, ["code.example", "forge.example"]);
        for gone in [
            "pass-word",
            "c2VjcmV0",
            "helper",
            "username",
            "tok-en",
            "/Users/",
        ] {
            assert!(!next.contains(gone), "{gone}: {next}");
        }
        for stays in [
            "bare = false",
            "hooksPath = /home/otter/hooks",
            "url = https://code.example/tide/pool.git",
            "url = git@forge.example:tide/pool.git",
            "+refs/heads/*:refs/remotes/origin/*",
        ] {
            assert!(next.contains(stays), "{stays}: {next}");
        }
        assert_eq!(
            signed_out("ssh://git@a.example/x ssh://git:pw@a.example"),
            "ssh://git@a.example/x ssh://a.example"
        );
    }
}
