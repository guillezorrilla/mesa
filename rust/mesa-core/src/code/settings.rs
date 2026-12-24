//! What Mesa sets in git for a host: a file of its own, which the person's ~/.gitconfig includes, so that
//! nothing of theirs is written over and all of it goes at once. It is read after what they have, and
//! git takes the first of two equal rules, so theirs hold.

use std::path::{Path, PathBuf};

use super::hosts::Host;
use crate::shared::process::shell_word;

/// Says that the program's login is Mesa's doing.
const MADE: &str = "mesa.login";

fn file(host: &Host) -> PathBuf {
    let home = crate::profile::context::home();
    Path::new(&home).join(format!(".mesa/git/{}.gitconfig", host.id))
}

fn git(args: &[&str]) -> Option<String> {
    let home = crate::profile::context::home();
    crate::git::command::git(&home, &[&["config"], args].concat())?.ok()
}

fn included(path: &str) -> bool {
    let all = git(&["--global", "--get-all", "include.path"]);
    all.is_some_and(|all| all.lines().any(|one| one == path))
}

pub fn on(host: &Host) -> bool {
    let file = file(host);
    file.exists() && included(&file.to_string_lossy())
}

/// Whether the login was made here.
pub fn made(host: &Host) -> bool {
    let file = file(host);
    git(&["--file", &file.to_string_lossy(), "--get", MADE]).is_some()
}

/// Whether the machine's git has a helper of its own for this very host.
pub fn own_helper(host: &Host) -> bool {
    let key = helper_key(host);
    let ours = file(host).to_string_lossy().into_owned();
    let all = git(&["--show-origin", "--get-all", &key]);
    all.is_some_and(|all| all.lines().any(|line| !line.contains(&ours)))
}

fn helper_key(host: &Host) -> String {
    format!("credential.https://{}.helper", host.host)
}

/// The rules that have `helper` alone answer git for this host.
pub fn helped(host: &Host, helper: &str) -> [(String, String); 2] {
    // An empty one first: git gives what this answers to each other helper to keep.
    [String::new(), helper.to_owned()].map(|value| (helper_key(host), value))
}

/// The rules that send its SSH addresses over https.
pub fn to_https(host: &Host) -> impl Iterator<Item = (String, String)> {
    let key = format!("url.https://{}/.insteadOf", host.host);
    host.ssh
        .iter()
        .map(move |ssh| (key.clone(), (*ssh).to_owned()))
}

/// What answers git for this host, from any shell: its path is whole.
fn helper(host: &Host) -> Option<String> {
    Some(match host.token {
        None => {
            let gh = crate::shared::programs::which::find(host.tool)?;
            format!("!{} auth git-credential", shell_word(gh.to_str()?))
        }
        Some(_) => {
            let mesa = crate::shared::self_path::exe()?;
            format!("!{} code credential", shell_word(mesa.to_str()?))
        }
    })
}

/// Puts them there; none when a file cannot be written.
pub fn write(host: &Host, made: bool) -> Option<()> {
    let own_helper = own_helper(host);
    let file = file(host);
    std::fs::create_dir_all(file.parent()?).ok()?;
    let new = file.with_extension("new");
    let _ = std::fs::remove_file(&new);
    let add = |key: &str, value: &str| {
        git(&["--file", &new.to_string_lossy(), "--add", key, value]).map(|_| ())
    };
    if !own_helper {
        for (key, value) in helped(host, &helper(host)?) {
            add(&key, &value)?;
        }
    }
    for (key, value) in to_https(host) {
        add(&key, &value)?;
    }
    if made {
        add(MADE, "true")?;
    }
    std::fs::rename(&new, &file).ok()?;
    let path = file.to_string_lossy();
    if !included(&path) {
        git(&["--global", "--add", "include.path", &path])?;
    }
    Some(())
}

/// Takes them away; none when that failed.
pub fn remove(host: &Host) -> Option<()> {
    let file = file(host);
    let path = file.to_string_lossy();
    if included(&path) {
        let args = [
            "--global",
            "--fixed-value",
            "--unset-all",
            "include.path",
            &path,
        ];
        git(&args)?;
    }
    match std::fs::remove_file(&file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => None,
        _ => Some(()),
    }
}
