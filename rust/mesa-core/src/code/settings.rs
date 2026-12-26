//! What Mesa sets in git for a host: a file of its own, which the person's ~/.gitconfig includes, so that
//! nothing of theirs is written over and all of it goes at once. It is read after what they have, and
//! git takes the first of two equal rules, so theirs hold. What Mesa has to remember of the host is in the
//! same file (notes.rs).

use std::path::{Path, PathBuf};

use super::github::typed;
use super::hosts::{Host, starts};
use super::notes::{Notes, entries};
use crate::shared::process::shell_word;

pub(super) fn file(host: &Host) -> PathBuf {
    let home = crate::profile::context::home();
    Path::new(&home).join(format!(".mesa/git/{}.gitconfig", host.id))
}

pub(super) fn git(args: &[&str]) -> Option<String> {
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

/// Whether the machine's git has a helper of its own for this very host.
pub fn own_helper(host: &Host) -> bool {
    let key = helper_key(&at(host));
    let ours = file(host).to_string_lossy().into_owned();
    let all = git(&["--show-origin", "--get-all", &key]);
    all.is_some_and(|all| all.lines().any(|line| !line.contains(&ours)))
}

fn at(host: &Host) -> String {
    format!("https://{}", host.host)
}

fn helper_key(url: &str) -> String {
    format!("credential.{url}.helper")
}

/// The rules that have `helper` alone answer git for `url`.
fn helped(url: &str, helper: &str) -> [(String, String); 2] {
    // An empty one first: git gives what this answers to each other helper to keep.
    [String::new(), helper.to_owned()].map(|value| (helper_key(url), value))
}

/// The rules for one run at `url`, where `helper` alone answers for this host.
pub fn for_once(host: &Host, url: &str, helper: &str) -> impl Iterator<Item = (String, String)> {
    let rules = helped(&at(host), helper).into_iter();
    // The longest rule holds, so none of the person's sends it over SSH.
    rules.chain([(format!("url.{url}.insteadOf"), url.to_owned())])
}

/// The rules that send its SSH addresses over https, by its own names and by the Mac's names for it.
fn to_https(host: &Host, notes: &Notes) -> Vec<(String, String)> {
    let key = format!("url.https://{}/.insteadOf", host.host);
    let named = notes.each("mesa.alias").flat_map(|alias| {
        // As one word before a colon it may be how an address of any host starts.
        let scheme = ["http", "https", "ssh", "git", "file", "ftp", "ftps"].contains(&alias);
        let bare = [format!("ssh://{alias}/"), format!("{alias}:")];
        starts(alias)
            .into_iter()
            .chain(bare.into_iter().take(if scheme { 1 } else { 2 }))
    });
    let all = host.ssh().chain(named);
    all.map(|ssh| (key.clone(), ssh)).collect()
}

/// Everything git is told of this host. A helper of the machine's own stays the one for it, but for the
/// repositories that only another account reads.
fn rules(host: &Host, notes: &Notes) -> Option<Vec<(String, String)>> {
    // Its path is whole, for any shell.
    let mesa = crate::shared::self_path::exe()?;
    let mut helper = format!("{} code credential", shell_word(mesa.to_str()?));
    // It asks gh, which a login shell may not have on its PATH.
    if host.token.is_none()
        && let Some(gh) = typed::real()
    {
        helper = format!(
            "PATH={}:\"$PATH\" {helper}",
            shell_word(gh.parent()?.to_str()?)
        );
    }
    let helper = format!("!{helper}");
    let urls: Vec<String> = match own_helper(host) {
        false => vec![at(host)],
        true => {
            let its = notes.repositories().map(|(repo, _)| repo);
            its.flat_map(|repo| ["", ".git"].map(|end| format!("{}/{repo}{end}", at(host))))
                .collect()
        }
    };
    let mut rules = Vec::new();
    for url in urls {
        rules.extend(helped(&url, &helper));
        if host.token.is_none() {
            // The account goes by the repository, so git has to say which.
            rules.push((format!("credential.{url}.useHttpPath"), "true".to_owned()));
        }
    }
    rules.extend(to_https(host, notes));
    Some(rules)
}

/// Changes what Mesa remembers of `host`, and writes the rules that follow from it. None when it could not.
pub fn change(host: &Host, with: impl FnOnce(&mut Notes)) -> Option<()> {
    let file = file(host);
    std::fs::create_dir_all(file.parent()?).ok()?;
    crate::shared::state::locked(&file, || {
        let mut notes = Notes::of(host);
        with(&mut notes);
        if host.token.is_none() {
            // Without it gh typed there uses its active account, as before.
            let _ = typed::place(notes.several());
        }
        let mut text = entries(&rules(host, &notes)?);
        text.push_str(&entries(notes.all()));
        if std::fs::read_to_string(&file).is_ok_and(|now| now == text) {
            return Some(());
        }
        let new = file.with_extension("new");
        std::fs::write(&new, text).ok()?;
        std::fs::rename(&new, &file).ok()
    })?
}

/// Has git use them; none when a file cannot be written.
pub fn turn_on(host: &Host) -> Option<()> {
    change(host, |_| ())?;
    let file = file(host);
    let path = file.to_string_lossy();
    if !included(&path) {
        git(&["--global", "--add", "include.path", &path])?;
    }
    Some(())
}

/// Brings the rules an earlier Mesa wrote up to this one's, on a machine that is signed in.
pub fn renew() {
    for host in super::hosts::HOSTS.iter().filter(|host| on(host)) {
        let _ = change(host, |_| ());
    }
}

/// Takes them away; none when that failed.
pub fn remove(host: &Host) -> Option<()> {
    if host.token.is_none() {
        typed::place(false)?;
    }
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
