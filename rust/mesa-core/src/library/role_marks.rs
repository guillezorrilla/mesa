//! The changes of roles in a Company library: marks `roles-<n>` beside the branch, so one admin's
//! signature is enough while the host asks two people for everything on main (ADR-0042). A mark is on
//! the first version, holds no file, and its message is the whole new list of people, so it can
//! change nothing but roles:
//!
//!     after <the mark before it, or the first version>
//!     at <the newest version when it was made> <its commit>
//!     <the list of people>

use crate::library::mark::Mark;
use crate::library::people::{self, Person};
use crate::library::repo::{APPROVED, ROLES, Repo};
use crate::library::role_change;

pub struct RoleChange {
    pub number: u32,
    /// The newest version when it was made: it holds for the ones after.
    at: u32,
    commit: String,
    pub people: Vec<Person>,
    /// What it did, in words.
    pub told: Vec<String>,
}

/// Who had which role when.
pub struct Roster {
    first: Vec<Person>,
    pub changes: Vec<RoleChange>,
    /// The marks after the last good one that were refused, each with why.
    pub refused: Vec<(u32, String)>,
}

impl Roster {
    /// The changes since the first version, `start` with the number `number` and `first` as its
    /// people, each checked against the one before it.
    pub fn read(repo: &Repo, start: &str, number: u32, first: Vec<Person>) -> Roster {
        let mut roster = Roster {
            first,
            changes: Vec::new(),
            refused: Vec::new(),
        };
        let mut last = start.to_owned();
        for (n, tag) in repo.marks(ROLES) {
            let text = repo.tag(&tag).unwrap_or_default();
            match next(repo, (start, number), &last, roster.now(), n, &text) {
                Ok(change) => {
                    roster.changes.push(change);
                    roster.refused.clear();
                    last = tag;
                }
                Err(why) => roster.refused.push((n, why)),
            }
        }
        roster
    }

    pub fn now(&self) -> &[Person] {
        self.changes.last().map_or(&self.first, |c| &c.people)
    }

    /// The people whose roles hold for the version `number`: someone removed keeps what they
    /// approved before, and approves nothing after.
    pub fn at(&self, number: u32) -> &[Person] {
        let before = self.changes.iter().rev().find(|c| c.at < number);
        before.map_or(&self.first, |c| &c.people)
    }

    /// The versions that were the newest when roles changed after `number`: nothing with that number
    /// is newer than they are.
    pub fn newest_at(&self, number: u32) -> impl Iterator<Item = &str> {
        let after = self.changes.iter().filter(move |c| c.at >= number);
        after.map(|c| c.commit.as_str())
    }
}

fn next(
    repo: &Repo,
    (start, first): (&str, u32),
    last: &str,
    now: &[Person],
    number: u32,
    text: &str,
) -> Result<RoleChange, String> {
    let unsigned = "it is not signed by one of the library's people";
    let mark = Mark::read(text).ok_or(unsigned)?;
    let by = mark.signer(now).ok_or(unsigned)?;
    if mark.name != format!("{ROLES}{number}") || mark.commit != start {
        return Err("its signature is for another change or library".into());
    }
    let odd = "it holds more than roles";
    let (after, rest) = mark.message.split_once('\n').ok_or(odd)?;
    let (at, list) = rest.split_once('\n').ok_or(odd)?;
    if after.strip_prefix("after ").ok_or(odd)? != last {
        return Err("it does not follow the last change of roles".into());
    }
    let (at, commit) = at
        .strip_prefix("at ")
        .and_then(|at| at.split_once(' '))
        .ok_or(odd)?;
    let at: u32 = at.parse().map_err(|_| odd)?;
    // A number no version has would leave the old roles in force for the ones to come.
    let version = |(n, tag): &(u32, String)| {
        let text = repo.tag(tag).unwrap_or_default();
        *n == at && Mark::read(&text).is_some_and(|m| m.commit == commit)
    };
    let known = (at, commit) == (first, start) || repo.marks(APPROVED).iter().any(version);
    if !known {
        return Err("it names a version the library does not have".into());
    }
    let people = people::read(list)?;
    if let Some(why) = role_change::refused(now, &people, &by.id) {
        return Err(why);
    }
    Ok(RoleChange {
        number,
        at,
        commit: commit.into(),
        told: role_change::told(now, &people, &by.login),
        people,
    })
}
