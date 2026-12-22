//! The seven checks a version of a Company library must pass before a Mac uses it
//! (docs/spikes/org-repo.md), walked from the last good one. What cannot be decided is refused.

use std::collections::HashSet;

use crate::library::content::{self, File};
use crate::library::host::Host;
use crate::library::people::{self, Person};
use crate::library::repo::{Commit, Entry, Repo};
use crate::library::roles::{self, Right};
use crate::library::signature;

/// A version that passed.
#[derive(Clone)]
pub struct Good {
    pub number: u32,
    pub commit: String,
    /// What it changes, in the proposer's words, and who that is.
    pub title: String,
    pub author: String,
    /// The approver's name at the host; none for the first version, which the Mac was given.
    pub approver: Option<String>,
    pub people: Vec<Person>,
    pub files: Vec<File>,
    tree: Vec<Entry>,
}

pub struct Walked {
    /// The versions after the last good one that passed, in order.
    pub good: Vec<Good>,
    /// The ones refused, each with why.
    pub refused: Vec<(u32, String)>,
}

/// The first version, by the commit id this Mac was given (check 1).
pub fn first(repo: &Repo, start: &str, shipped: &[String]) -> Result<Good, String> {
    let commits = repo.commits(None, start).unwrap_or_default();
    let commit = commits.into_iter().next().filter(|c| c.id == start);
    let commit =
        commit.ok_or("the repository does not have the first version this Mac was given")?;
    if !repo.in_main(start) {
        return Err(
            "the first version this Mac was given is not in the library's main branch".into(),
        );
    }
    // Its own signed mark says its number. Anyone's unsigned one could name a high number, which would
    // hide every version after it; without a good mark, 1 hides none.
    let good = held(repo, &commit, 1, None, shipped)?;
    let own = |(number, tag): &(u32, String)| {
        let text = repo.tag(tag).unwrap_or_default();
        signed(&text, &good.people)
            .is_some_and(|(m, _)| m.commit == start && m.name == format!("approved-{number}"))
    };
    let number = repo.marks().iter().find(|m| own(m)).map_or(1, |(n, _)| *n);
    Ok(Good { number, ..good })
}

/// The version this Mac uses, read again as it was approved.
pub fn current(repo: &Repo, number: u32, commit: &str, shipped: &[String]) -> Result<Good, String> {
    let commits = repo.commits(None, commit).unwrap_or_default();
    let found = commits.into_iter().next().filter(|c| c.id == commit);
    let found = found.ok_or("the version in use is not in this Mac's copy of the repository")?;
    held(repo, &found, number, None, shipped)
}

/// Every version after `from`, each checked against the last good one before it.
pub fn walk(repo: &Repo, host: Host, from: Good, shipped: &[String]) -> Walked {
    let mut last = from;
    let mut walked = Walked {
        good: Vec::new(),
        refused: Vec::new(),
    };
    for (number, tag) in repo.marks() {
        if number <= last.number {
            continue;
        }
        match next(repo, host, &last, number, &tag, shipped) {
            Ok(good) => {
                last = good.clone();
                walked.good.push(good);
            }
            Err(why) => walked.refused.push((number, why)),
        }
    }
    walked
}

struct Mark<'a> {
    commit: &'a str,
    name: &'a str,
    signed: &'a str,
    signature: &'a str,
}

/// A mark's tag object, read the one way git writes it: `object`, `type commit`, `tag`, `tagger`,
/// its message, and one SSH signature over all of that at its end.
fn mark(text: &str) -> Option<Mark<'_>> {
    let at = text.find("-----BEGIN ")?;
    let (signed, signature) = text.split_at(at);
    signed.ends_with('\n').then_some(())?;
    let (head, _) = signed.split_once("\n\n")?;
    let mut lines = head.split('\n');
    let commit = lines.next()?.strip_prefix("object ")?;
    (lines.next()? == "type commit").then_some(())?;
    let name = lines.next()?.strip_prefix("tag ")?;
    lines.next()?.strip_prefix("tagger ")?;
    lines.next().is_none().then_some(Mark {
        commit,
        name,
        signed,
        signature,
    })
}

/// The mark `text` holds and who of `people` signed it, someone who may approve at least a part.
fn signed<'a, 'p>(text: &'a str, people: &'p [Person]) -> Option<(Mark<'a>, &'p Person)> {
    let mark = mark(text)?;
    let approves = |p: &&Person| {
        let part = |part| roles::may(p.role, &p.parts, Right::Approve(part));
        roles::PARTS.into_iter().any(part)
    };
    let keyed = |p: &'p Person| Some((p, p.key.clone()?));
    let signers = people.iter().filter(approves).filter_map(keyed);
    let (signers, keys): (Vec<&Person>, Vec<_>) = signers.unzip();
    let by = signature::signer(mark.signature, mark.signed.as_bytes(), "git", &keys)?;
    Some((mark, signers[by]))
}

fn next(
    repo: &Repo,
    host: Host,
    last: &Good,
    number: u32,
    tag: &str,
    shipped: &[String],
) -> Result<Good, String> {
    // 2. Signed by someone who may approve, as the last good version has it.
    let text = repo.tag(tag).unwrap_or_default();
    let (mark, by) = signed(&text, &last.people).ok_or("it is not signed by an approver")?;
    // 3. For this number.
    if mark.name != format!("approved-{number}") {
        return Err("its signature is for another version".into());
    }
    // 4. In a straight line after the last good one.
    let after = || format!("it does not follow version {}", last.number);
    if !repo.follows(&last.commit, mark.commit) {
        return Err(after());
    }
    let commits = repo.commits(Some(&last.commit), mark.commit);
    let commits = commits.ok_or_else(after)?;
    if commits.is_empty() || commits.iter().any(|c| c.parents != 1) {
        return Err(after());
    }
    // 5. By nobody who approves it.
    let mut authors = Vec::new();
    for commit in &commits {
        let author = host.author(&commit.address);
        authors.push(author.ok_or("nobody can tell whose change it is")?);
    }
    if authors.contains(&by.id) {
        return Err(format!("{} approved their own change", by.login));
    }
    // 6. Through the company's repository.
    if !repo.in_main(mark.commit) {
        return Err("it did not go through the company's repository".into());
    }
    // 7. Only what a library may hold, and only what this approver may approve.
    let good = held(repo, &commits[0], number, Some(by.login.clone()), shipped)?;
    let changed = changed(&last.tree, &good.tree);
    for path in &changed {
        let right = roles::needed(path);
        if !roles::may(by.role, &by.parts, right) {
            return Err(format!(
                "{} approved {path}, but {}",
                by.login,
                roles::refusal(right)
            ));
        }
    }
    for author in &authors {
        let known = last.people.iter().find(|p| p.id == *author);
        let own_line = changed.iter().all(|p| ["people", "CODEOWNERS"].contains(p));
        if !known.map_or(own_line, |p| roles::may(p.role, &p.parts, Right::Propose)) {
            return Err("its author is not one of the library's people".into());
        }
    }
    // Who only wrote something else beside a change of the people did not make that change.
    let by_them = repo.commits_of("people", &last.commit, mark.commit);
    for commit in by_them.ok_or_else(after)? {
        let author = host.author(&commit.address).unwrap_or_default();
        if let Some(why) = people::refused_change(&last.people, &good.people, &author) {
            return Err(why);
        }
    }
    Ok(good)
}

/// The paths that differ between two versions: added, changed or gone.
fn changed<'a>(before: &'a [Entry], after: &'a [Entry]) -> Vec<&'a str> {
    let set = |all: &'a [Entry]| all.iter().collect::<HashSet<&Entry>>();
    let differ = set(before);
    let differ = differ
        .symmetric_difference(&set(after))
        .copied()
        .collect::<Vec<_>>();
    differ.into_iter().map(|e| e.path.as_str()).collect()
}

/// The files of `commit`, when a library may hold them.
fn held(
    repo: &Repo,
    commit: &Commit,
    number: u32,
    approver: Option<String>,
    shipped: &[String],
) -> Result<Good, String> {
    let tree = repo.tree(&commit.id)?;
    let files = repo.files(&tree).ok_or("its files do not read")?;
    if let Some(why) = content::refusal(&files, shipped) {
        return Err(why);
    }
    let people = files.iter().find(|f| f.path == "people");
    let people = people.map(|f| String::from_utf8_lossy(&f.bytes));
    let short = |text: &str| -> String {
        let text = crate::shared::untrusted::clean(text);
        text.chars().take(200).collect()
    };
    Ok(Good {
        number,
        commit: commit.id.clone(),
        title: short(&commit.subject),
        author: short(&commit.name),
        approver,
        people: people::read(&people.unwrap_or_default())?,
        files,
        tree,
    })
}
