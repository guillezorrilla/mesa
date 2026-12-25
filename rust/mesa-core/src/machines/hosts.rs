//! The names in the person's SSH config, for the dialog that adds a machine to offer: not those that lead to
//! where code is. Read, never written.

use std::path::{Path, PathBuf};

use crate::git::remote::{one_name, ssh_host};

/// The aliases of `~/.ssh/config` and the files it includes, in order: patterns, code hosts and names
/// Mesa would refuse left out.
pub fn list() -> Vec<String> {
    let home = PathBuf::from(crate::profile::context::home());
    let mut found = Vec::new();
    read(&home, &home.join(".ssh/config"), 0, &mut found);
    // Each asks `ssh`, which connects to nothing for it.
    let code: Vec<bool> = std::thread::scope(|s| {
        let asked: Vec<_> = found
            .iter()
            .map(|name| s.spawn(|| code_host(name)))
            .collect();
        let asked = asked.into_iter();
        asked.map(|one| one.join().unwrap_or(false)).collect()
    });
    let mut code = code.into_iter();
    found.retain(|_| !code.next().unwrap_or(false));
    found
}

/// Where else code is, beside the hosts Mesa has a sign-in for: nobody makes a machine of these.
const OTHERS: [&str; 6] = [
    "gitlab.com",
    "altssh.gitlab.com",
    "codeberg.org",
    "git.sr.ht",
    "ssh.dev.azure.com",
    "vs-ssh.visualstudio.com",
];

/// Whether `name` is where code is, or leads there.
fn code_host(name: &str) -> bool {
    let is =
        |host: &str| OTHERS.contains(&host) || crate::code::hosts::of(one_name(host)).is_some();
    is(name) || ssh_host(name).is_some_and(|host| is(&host))
}

fn read(home: &Path, file: &Path, depth: u8, found: &mut Vec<String>) {
    // As deep as ssh itself follows an Include.
    if depth > 16 {
        return;
    }
    let Ok(text) = std::fs::read(file) else {
        return;
    };
    for line in String::from_utf8_lossy(&text).lines() {
        let line = line.trim();
        let Some(end) = line.find(|c: char| c.is_whitespace() || c == '=') else {
            continue;
        };
        let (word, rest) = line.split_at(end);
        let values = rest
            .trim_start_matches(|c: char| c.is_whitespace() || c == '=')
            .split_whitespace()
            .map(|v| v.trim_matches('"'));
        if word.eq_ignore_ascii_case("host") {
            for name in values.take_while(|v| !v.starts_with('#')) {
                if super::store::valid(name) && !found.iter().any(|f| f == name) {
                    found.push(name.to_owned());
                }
            }
        } else if word.eq_ignore_ascii_case("include") {
            for included in values.flat_map(|v| included(home, v)) {
                read(home, &included, depth + 1, found);
            }
        }
    }
}

/// The files `Include <value>` names, a relative one from `~/.ssh`.
/// shortcut: a `*` only in the file's name, which is how configs are split; more when one needs it.
fn included(home: &Path, value: &str) -> Vec<PathBuf> {
    let path = match value.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => home.join(".ssh").join(value),
    };
    let (Some(folder), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
    else {
        return Vec::new();
    };
    let Some((start, end)) = name.split_once('*') else {
        return vec![path];
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.len() >= start.len() + end.len()
                    && !n.starts_with('.')
                    && n.starts_with(start)
                    && n.ends_with(end)
            })
        })
        .collect();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_come_from_the_config_and_what_it_includes() {
        let home = std::env::temp_dir().join(format!("mesa-hosts-{}", std::process::id()));
        std::fs::create_dir_all(home.join(".ssh/conf.d")).unwrap();
        std::fs::write(
            home.join(".ssh/config"),
            "Include conf.d/*.conf\nHost *\n  ServerAliveInterval 5\nhost=tide-pool  kelp-* !no # mine\n",
        )
        .unwrap();
        std::fs::write(
            home.join(".ssh/conf.d/a.conf"),
            "Host north-pier tide-pool\n",
        )
        .unwrap();
        std::fs::write(home.join(".ssh/conf.d/b.old"), "Host gone\n").unwrap();
        let mut found = Vec::new();
        super::read(&home, &home.join(".ssh/config"), 0, &mut found);
        std::fs::remove_dir_all(&home).unwrap();
        assert_eq!(found, ["north-pier", "tide-pool"]);
    }
}
