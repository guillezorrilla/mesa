//! Which GitHub account a repository of this machine uses, where there is more than one: the one that can read
//! it, found by a read alone and kept (notes.rs). Where several can, the one its address points to, and else the
//! person says.

use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

use super::accounts::{self, One};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::code::account::Login;
use crate::code::hosts::{Host, by_id};
use crate::code::notes::Notes;
use crate::code::projects::{self, Tried};
use crate::code::settings;
use crate::shared::at_once::at_once;

/// For all the accounts together, as git waits for it.
const READS: Duration = Duration::from_secs(10);

/// Why no account is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stuck {
    /// More than one can read it.
    Several,
    Nobody,
    /// GitHub or gh did not answer.
    Silent,
}

impl Stuck {
    pub fn words(self, repo: &str) -> String {
        match self {
            Stuck::Several => format!(
                "more than one GitHub account of this machine can read {repo}: choose one with mesa code use {repo} <account>"
            ),
            Stuck::Nobody => format!("no GitHub account of this machine can read {repo}"),
            Stuck::Silent => format!("GitHub did not say which account can read {repo}"),
        }
    }
}

/// The accounts that can read a repository.
pub struct Readers {
    pub names: Vec<String>,
    /// One of them could not be asked.
    silent: bool,
}

/// `owner/name` of what git calls it: with `.git`, or a part of it as LFS has.
pub fn repository(path: &str) -> Option<String> {
    let mut parts = path.trim_matches('/').split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let name = name.strip_suffix(".git").unwrap_or(name);
    // A name may start with a dot, as `.github` does.
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    let ok = |part: &str| (1..=100).contains(&part.len()) && part.bytes().all(plain);
    let whole =
        ok(owner) && ok(name) && !owner.starts_with(['.', '-']) && ![".", ".."].contains(&name);
    whole.then(|| format!("{owner}/{name}"))
}

pub fn readers(host: &Host, repo: &str, all: &[One]) -> Readers {
    let works = all.iter().filter(|one| one.login == Login::Works);
    let asked: Vec<(&str, Tried)> = at_once(works, |one| {
        let read = accounts::token(&one.name).map_or(Tried::NoAnswer, |token| {
            projects::reads(host, repo, &one.name, &token, READS)
        });
        (one.name.as_str(), read)
    });
    let can = asked.iter().filter(|(_, tried)| *tried == Tried::Reached);
    Readers {
        names: can.map(|(name, _)| (*name).to_owned()).collect(),
        silent: all.iter().any(|one| one.login == Login::Unknown)
            || asked
                .iter()
                .any(|(_, tried)| matches!(tried, Tried::NoAnswer | Tried::NoSuchHost)),
    }
}

/// The one account that all of `accounts` are.
fn agreed<'a>(mut accounts: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let first = accounts.next()?;
    accounts.all(|one| one == first).then_some(first)
}

/// The account of `readers` for `repo`. `user` is the name its address has, and `peers`
/// the repositories whose addresses have the same alias.
pub fn settle(
    host: &Host,
    repo: &str,
    readers: &Readers,
    user: Option<&str>,
    peers: &[String],
) -> Result<String, Stuck> {
    let notes = Notes::of(host);
    let points = [
        user,
        agreed(peers.iter().filter_map(|peer| notes.account(peer))),
        repo.split('/').next(),
    ];
    let named = |point: &str| {
        let mut names = readers.names.iter();
        names.find(|name| name.eq_ignore_ascii_case(point))
    };
    match readers.names.as_slice() {
        [] if readers.silent => Err(Stuck::Silent),
        [] => Err(Stuck::Nobody),
        [one] => Ok(one.clone()),
        _ => {
            let mut points = points.into_iter().flatten();
            points.find_map(named).cloned().ok_or(Stuck::Several)
        }
    }
}

/// Keeps `account` for `repo`, unless one that could not be asked may read it too.
pub fn keep(host: &Host, repo: &str, readers: &Readers, account: &str) {
    if !readers.silent {
        let _ = settings::change(host, |notes| notes.keep(repo, account));
    }
}

/// The account for a repository that has none kept, as git waits for it.
fn find(host: &'static Host, repo: &str, user: Option<&str>) -> Result<String, Stuck> {
    let (done, found) = mpsc::channel();
    let (repo, user) = (repo.to_owned(), user.map(str::to_owned));
    std::thread::spawn(move || {
        let look = || {
            let all = accounts::all().ok_or(Stuck::Silent)?;
            let readers = readers(host, &repo, &all);
            let account = settle(host, &repo, &readers, user.as_deref(), &[])?;
            // Anyone may have written the name in an address, as a submodule's. And what is kept is taken from
            // a helper of the machine's own.
            let sure = user.is_none() || readers.names.len() == 1;
            if sure && !settings::own_helper(host) {
                keep(host, &repo, &readers, &account);
            }
            Ok(account)
        };
        let _ = done.send(look());
    });
    found.recv_timeout(READS).unwrap_or(Err(Stuck::Silent))
}

/// The account for the repository that `path` names, and its token; none where gh's own is the only one. It never
/// falls back to another account.
pub fn signed(
    host: &'static Host,
    path: &str,
    user: Option<&str>,
) -> Result<Option<(String, String)>, String> {
    let notes = Notes::of(host);
    let Some(repo) = repository(path) else {
        return match notes.several() {
            true => Err("the address names no repository of GitHub's".to_owned()),
            false => Ok(None),
        };
    };
    let kept = notes.account(&repo);
    let account = match kept {
        Some(account) => account.to_owned(),
        None if !notes.several() => return Ok(None),
        None => find(host, &repo, user).map_err(|stuck| stuck.words(&repo))?,
    };
    if let Some(token) = accounts::token(&account) {
        return Ok(Some((account, token)));
    }
    // One signed out by hand is forgotten, and its repositories find another.
    accounts::look(host);
    if kept.is_some() && Notes::of(host).account(&repo).is_none() {
        return signed(host, path, user);
    }
    Err(format!(
        "gh gave no token for {account}, the account that {repo} uses"
    ))
}

/// `mesa code use`: the person's own choice for a project, or for a repository as `owner/name`. It is tried first.
pub fn choose(call: &Call, what: &str, account: &str) -> Result<Value, Failure> {
    let host = by_id("github").ok_or_else(|| Failure::internal("no GitHub"))?;
    let of_project = projects::listed(call, &[])?
        .into_iter()
        .find(|project| project.name == what);
    let repo = match of_project {
        Some(project) if project.host == host.host => project.repo,
        Some(_) => return Err(Failure::usage(format!("{what} is not on GitHub"))),
        None => repository(what).filter(|repo| repo == what),
    };
    let repo = repo.ok_or_else(|| {
        Failure::new(
            "not_found",
            format!("no project or repository named {what}"),
        )
    })?;
    let all = accounts::look(host)
        .ok_or_else(|| Failure::internal("gh did not list its accounts: it may be too old"))?;
    let one = all
        .iter()
        .find(|one| one.name.eq_ignore_ascii_case(account))
        .ok_or_else(|| {
            let known: Vec<&str> = all.iter().map(|one| one.name.as_str()).collect();
            Failure::usage(format!(
                "no GitHub account {account} on this machine: {}",
                known.join(", ")
            ))
        })?;
    let token = accounts::token(&one.name)
        .ok_or_else(|| Failure::internal(format!("gh gave no token for {}", one.name)))?;
    match projects::reads(host, &repo, &one.name, &token, READS) {
        Tried::Reached => {}
        Tried::NoAnswer | Tried::NoSuchHost => {
            return Err(Failure::internal("GitHub did not answer"));
        }
        _ => {
            return Err(Failure::usage(format!(
                "{} cannot read {repo}, so nothing changed",
                one.name
            )));
        }
    }
    let kept = settings::change(host, |notes| notes.keep(&repo, &one.name));
    kept.and_then(|()| settings::turn_on(host))
        .ok_or_else(|| Failure::internal("git's settings could not be written"))?;
    Ok(json!({"project": what, "account": one.name}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_the_first_two_parts_of_its_path() {
        for path in [
            "tide/cove",
            "tide/cove.git",
            "/tide/cove.git/info/lfs",
            "tide/cove/",
        ] {
            assert_eq!(repository(path).as_deref(), Some("tide/cove"), "{path}");
        }
        assert_eq!(
            repository("tide/.github.git").as_deref(),
            Some("tide/.github")
        );
        for path in [
            "",
            "tide",
            "tide/../cove",
            "ti\"de/cove",
            "tide/.git",
            ".tide/cove",
            "-t/cove",
        ] {
            assert_eq!(repository(path), None, "{path}");
        }
    }
}
