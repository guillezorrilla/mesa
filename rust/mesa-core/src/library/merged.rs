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
    let (number, newest) = &all[all.len() - 1];
    let files = held(repo, &tip, shipped).map_err(|why| (*number, why))?;
    // Those that brought something since, by what the host says of each.
    let many = if last.is_some() { all.len() } else { 1 };
    let new = all.iter().rev().take(many);
    let new = new.take_while(|(_, c)| Some(c.id.as_str()) != last);
    let new: Vec<&Commit> = new.map(|(_, c)| c).collect();
    let count = new.len();
    let mut said: Vec<&Merge> = new.into_iter().filter_map(|c| of(merges, c)).collect();
    said.reverse();
    let mut good = described(*number, newest);
    if !said.is_empty() {
        let join = |all: Vec<&str>, with: &str| {
            let mut once: Vec<&str> = Vec::new();
            for one in all {
                if !one.is_empty() && !once.contains(&one) {
                    once.push(one);
                }
            }
            once.join(with)
        };
        good.title = short(&join(said.iter().map(|m| &*m.title).collect(), "; "));
        good.author = join(said.iter().map(|m| &*m.author).collect(), " and ");
        let by = said
            .iter()
            .flat_map(|m| m.approvers.iter().map(String::as_str));
        // One that nobody approved, or that no pull request brought, is not covered by another's
        // approver.
        let all = said.len() == count && said.iter().all(|m| !m.approvers.is_empty());
        good.approver = all.then(|| join(by.collect(), " and "));
        good.url = said.last().map(|m| m.url.clone());
    }
    good.files = files;
    Ok(good)
}

/// What the host says of the pull request that brought `commit`.
pub fn of<'a>(merges: &'a [Merge], commit: &Commit) -> Option<&'a Merge> {
    merges.iter().find(|m| m.commit == commit.id)
}

/// A version in its commit's own words, which prove nothing.
fn described(number: u32, commit: &Commit) -> Good {
    Good {
        number,
        commit: commit.id.clone(),
        title: short(&commit.subject),
        author: short(&commit.name),
        approver: None,
        url: None,
        at: Some(commit.at),
        files: Vec::new(),
    }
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
