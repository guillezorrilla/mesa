//! Which GitHub account a repository of this machine uses, where there is more than one: the one that can read
//! it, found by a read alone and kept (notes.rs). Where several can, the one its address points to, and else the
//! person says.

use std::time::Duration;

use serde_json::{Value, json};

use super::account::Login;
use super::accounts::{self, One};
use super::hosts::{Host, by_id};
use super::notes::Notes;
use super::projects::{self, Tried};
use super::settings;
use super::tries::at_once;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::git::remote::address_of;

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
    let address = address_of(&format!("https://github.com/{owner}/{name}"))?;
    address.strip_prefix("github.com/").map(str::to_owned)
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
        silent: asked
            .iter()
            .any(|(_, tried)| matches!(tried, Tried::NoAnswer | Tried::NoSuchHost)),
    }
}

/// The one account that all of `accounts` are.
fn agreed<'a>(mut accounts: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let first = accounts.next()?;
    accounts.all(|one| one == first).then_some(first)
}

/// The account of `readers` for `repo`, kept when it is sure. `user` is the name its address has, and `peers`
/// the repositories whose addresses have the same alias.
pub fn settle(
    host: &Host,
    repo: &str,
    readers: &Readers,
    user: Option<&str>,
    peers: &[String],
) -> Result<String, Stuck> {
    let notes = Notes::of(host);
    let owner = |repo: &str| repo.split('/').next().unwrap_or_default().to_lowercase();
    let its = owner(repo);
    let points = [
        user,
        agreed(peers.iter().filter_map(|peer| notes.account(peer))),
        Some(its.as_str()),
        agreed(
            notes
                .repositories()
                .filter(|(other, _)| owner(other) == its)
                .map(|(_, account)| account),
        ),
    ];
    let named = |point: &str| {
        let mut names = readers.names.iter();
        names.find(|name| name.eq_ignore_ascii_case(point))
    };
    let found = match readers.names.as_slice() {
        [] if readers.silent => return Err(Stuck::Silent),
        [] => return Err(Stuck::Nobody),
        [one] => one,
        _ => points
            .into_iter()
            .flatten()
            .find_map(named)
            .ok_or(Stuck::Several)?,
    };
    // One that could not be asked may read it too.
    if !readers.silent {
        let _ = settings::change(host, |notes| notes.keep(repo, found));
    }
    Ok(found.clone())
}

/// The account that `repo` uses, found when none is kept; none where gh's own is the only one.
pub fn of(host: &Host, repo: &str, user: Option<&str>) -> Result<Option<String>, Stuck> {
    let notes = Notes::of(host);
    if let Some(account) = notes.account(repo) {
        return Ok(Some(account.to_owned()));
    }
    if !notes.several() {
        return Ok(None);
    }
    let all = accounts::all().ok_or(Stuck::Silent)?;
    settle(host, repo, &readers(host, repo, &all), user, &[]).map(Some)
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
        for path in ["", "tide", "tide/../cove", "ti\"de/cove", "tide/.git"] {
            assert_eq!(repository(path), None, "{path}");
        }
    }
}
