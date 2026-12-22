//! A Company library whose changes are merged at the host: its newest version is the newest commit of the
//! main branch, whoever the host let merge it. Each Mac still goes only forward from the version it
//! has, and refuses what no library may hold.

use crate::library::check::{Good, short};
use crate::library::content;
use crate::library::host_merges::Merge;
use crate::library::place::State;
use crate::library::repo::{Commit, Repo};

/// The versions from `start` to `tip`, the first one first: each commit the main branch had, with its
/// number.
pub fn versions(repo: &Repo, start: &str, tip: &str) -> Option<Vec<(u32, Commit)>> {
    let first = repo.commits(None, start)?.into_iter().next()?;
    let mut all = repo.first_parents(start, tip)?;
    all.push(first);
    all.reverse();
    Some((1..).zip(all).collect())
}

/// The main branch as it is now, for a Mac that has the version at `last` or none yet; the number it
/// would have and why it is refused.
pub fn newest(
    repo: &Repo,
    (start, last): (&str, Option<&str>),
    shipped: &[String],
    merges: &[Merge],
) -> Result<Good, (u32, String)> {
    let gone = "the main branch no longer holds the version this Mac has: someone rewrote it at the host. Ask whoever runs the library";
    let tip = repo.main().ok_or((0, gone.to_owned()))?;
    if !repo.follows(start, &tip) || last.is_some_and(|last| !repo.follows(last, &tip)) {
        return Err((0, gone.into()));
    }
    let all = versions(repo, start, &tip).ok_or((0, "its commits do not read".to_owned()))?;
    let number = all.len() as u32;
    let files = held(repo, &tip, shipped).map_err(|why| (number, why))?;
    let mut good = told(&all, last, merges);
    good.files = files;
    Ok(good)
}

/// The version at `tip` as the host tells of it, when a look before this one had no answer.
pub fn told_later(
    repo: &Repo,
    (start, last, tip): (&str, &str, &str),
    merges: &[Merge],
) -> Option<Good> {
    Some(told(&versions(repo, start, tip)?, Some(last), merges))
}

/// The newest of `all`, in the words of each change since `last`. One that nobody approved, or that no
/// pull request brought, is not covered by another's approver or link.
fn told(all: &[(u32, Commit)], last: Option<&str>, merges: &[Merge]) -> Good {
    let (number, newest) = &all[all.len() - 1];
    let many = if last.is_some() { all.len() } else { 1 };
    let new = all.iter().rev().take(many);
    let new = new.take_while(|(_, c)| Some(c.id.as_str()) != last);
    let new: Vec<(&Commit, Option<&Merge>)> = new.map(|(_, c)| (c, of(merges, c))).collect();
    let join = |all: Vec<&str>, with: &str| {
        let mut once: Vec<&str> = Vec::new();
        for one in all.into_iter().rev().filter(|one| !one.is_empty()) {
            if !once.contains(&one) {
                once.push(one);
            }
        }
        once.join(with)
    };
    let titles = new
        .iter()
        .map(|(c, m)| m.map_or(&*c.subject, |m| &*m.title));
    let authors = new.iter().map(|(c, m)| m.map_or(&*c.name, |m| &*m.author));
    let approved = |m: &Option<&Merge>| m.is_some_and(|m| !m.approvers.is_empty());
    let by = new
        .iter()
        .filter_map(|(_, m)| *m)
        .flat_map(|m| &m.approvers);
    let all_approved = !new.is_empty() && new.iter().all(|(_, m)| approved(m));
    Good {
        number: *number,
        commit: newest.id.clone(),
        title: short(&join(titles.collect(), "; ")),
        author: short(&join(authors.collect(), " and ")),
        approver: all_approved.then(|| join(by.map(String::as_str).collect(), " and ")),
        url: of(merges, newest).map(|m| m.url.clone()),
        at: Some(newest.at),
        files: Vec::new(),
    }
}

/// What the host says of the pull request that brought `commit`, whose id Bitbucket gives the start of.
pub fn of<'a>(merges: &'a [Merge], commit: &Commit) -> Option<&'a Merge> {
    let same = |m: &&Merge| m.commit.len() >= 12 && commit.id.starts_with(&m.commit);
    merges.iter().find(same)
}

/// The library's own files at `commit`, when a library may hold them.
fn held(repo: &Repo, commit: &str, shipped: &[String]) -> Result<Vec<content::File>, String> {
    let entries = repo.held(repo.sure_tree(commit)?);
    let files = repo.files(&entries).ok_or("its files do not read")?;
    content::refusal(&files, shipped).map_or(Ok(files), Err)
}

/// The commit of the version `number`.
pub fn commit(repo: &Repo, state: &State, number: u32) -> Option<String> {
    let all = versions(repo, &state.start, &state.version.commit)?;
    all.into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, c)| c.id)
}
