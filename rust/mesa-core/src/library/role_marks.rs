//! The changes of roles in a Company library: marks `roles-<n>` beside the branch, so one admin's
//! signature is enough while the host asks two people for everything on main (ADR-0042). A mark is on
//! the first version, holds no file, and its message is the whole new list of people, so it can
//! change nothing but roles:
//!
//! ```text
//! after <the mark before it, or the first version>
//! at <the newest version when it was made> <its commit>
//! <the list of people>
//! ```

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
    /// The first version: its number and commit.
    start: (u32, String),
    /// The mark of the last good change, or the first version.
    last: String,
    /// Everyone who was removed, as they were then.
    pub gone: Vec<Person>,
    pub changes: Vec<RoleChange>,
    /// The marks after the last good one that were refused, each with why.
    pub refused: Vec<(u32, String)>,
}

impl Roster {
    /// Of a library that has no people of its own.
    pub fn nobody() -> Roster {
        Roster {
            first: Vec::new(),
            start: (0, String::new()),
            last: String::new(),
            gone: Vec::new(),
            changes: Vec::new(),
            refused: Vec::new(),
        }
    }

    /// The changes since the first version, `start` with the number `first_number` and `first` as its
    /// people, each checked against the one before it.
    pub fn read(repo: &Repo, start: &str, first_number: u32, first: Vec<Person>) -> Roster {
        let mut roster = Roster {
            first,
            start: (first_number, start.to_owned()),
            last: start.to_owned(),
            gone: Vec::new(),
            changes: Vec::new(),
            refused: Vec::new(),
        };
        let (marks, beyond) = repo.line(ROLES, 0);
        for (n, tag) in marks {
            let text = repo.tag(&tag).unwrap_or_default();
            // Of the library before it was started again.
            let older = |m: Mark| m.commit != start && repo.follows(m.commit, start);
            if Mark::read(&text).is_some_and(older) {
                continue;
            }
            let since = roster.changes.last();
            let since = since.map_or((first_number, start), |c| (c.at, c.commit.as_str()));
            match next(
                repo,
                (start, first_number, since),
                &roster.last,
                (roster.now(), &roster.gone),
                n,
                &text,
            ) {
                Ok(change) => {
                    roster.leave(&change.people);
                    roster.changes.push(change);
                    roster.refused.clear();
                    roster.last = tag;
                }
                Err(why) => roster.refused.push((n, why)),
            }
        }
        let missing = |n| (n, "a change of roles before it is missing".to_owned());
        roster.refused.extend(beyond.into_iter().map(missing));
        roster
    }

    /// The number and message of the mark that would make `people` the list from now on. It names the
    /// newest mark of a version in the main branch, a refused one too, so an approval from before a
    /// yes never counts by it.
    pub fn next(&self, repo: &Repo, people: &[Person]) -> (u32, String) {
        let number = repo.line(ROLES, 0).0.last().map_or(0, |(n, _)| *n) + 1;
        let named = |(n, tag): &(u32, String)| {
            let text = repo.tag(tag)?;
            let commit = Mark::read(&text)?.commit;
            repo.in_main(commit).then(|| (*n, commit.to_owned()))
        };
        let versions = repo.line(APPROVED, self.start.0).0;
        let (at, commit) = versions
            .iter()
            .rev()
            .find_map(named)
            .unwrap_or(self.start.clone());
        let people = people::written(people);
        let message = format!("after {}\nat {at} {commit}\n{people}", self.last);
        (number, message)
    }

    /// Keeps who is no longer among `people` as they were, for when they come back.
    fn leave(&mut self, people: &[Person]) {
        let here = |p: &Person| people.iter().any(|q| q.id == p.id);
        let mut gone = self.now().to_vec();
        gone.append(&mut self.gone);
        gone.retain(|p| !here(p));
        self.gone = gone;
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
    (start, first, since): (&str, u32, (u32, &str)),
    last: &str,
    (now, gone): (&[Person], &[Person]),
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
    // One that is not there, or is older than the change before, cannot say from when it holds:
    // then from as early as that change, so nobody it removes keeps a right meanwhile.
    let version = |(n, tag): &(u32, String)| {
        let text = repo.tag(tag).unwrap_or_default();
        *n == at && Mark::read(&text).is_some_and(|m| m.commit == commit)
    };
    let known = at > since.0 && repo.line(APPROVED, first).0.iter().any(version);
    let (at, commit) = if known { (at, commit) } else { since };
    let people = people::read(list)?;
    if let Some(why) = role_change::refused((now, gone), &people, &by.id) {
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
