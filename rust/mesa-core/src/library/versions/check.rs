//! The seven checks a version of a Company library must pass before a Mac uses it
//! (docs/spikes/org-repo.md), walked from the last good one. What cannot be decided is refused.

use std::collections::{BTreeSet, HashSet};

use crate::library::people::role_marks::Roster;
use crate::library::people::roles::{self, PARTS, Right, Role};
use crate::library::people::{self, Person};
use crate::library::proposals::proposal::Proposal;
use crate::library::repo::log::Commit;
use crate::library::repo::{APPROVED, Entry, Repo};
use crate::library::signing::mark::Mark;
use crate::library::versions::content::{self, File};
use crate::library::versions::ledger::{self, Ledger};

/// What an approval says.
pub const YES: &str = "Yes\n";

/// A version that passed.
#[derive(Clone, Default)]
pub struct Good {
    pub number: u32,
    pub commit: String,
    /// What it changes, in the proposer's words.
    pub title: String,
    /// Who proposed it; empty when its approver took something back alone.
    pub author: String,
    /// The approver's name at the host; none for the first version, which the Mac was given.
    pub approver: Option<String>,
    /// Its pull request's page, where the host merges the changes.
    pub url: Option<String>,
    /// When its approver says they signed it, in seconds.
    pub at: Option<i64>,
    pub files: Vec<File>,
}

pub struct Walked {
    /// The versions after the last good one that passed, in order.
    pub good: Vec<Good>,
    /// The ones refused, each with why.
    pub refused: Vec<(u32, String)>,
    pub ledger: Ledger,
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
    // Every later version holds the first people too, some of them removed since.
    if commit.parents.len() > 1 || !repo.starts(start) {
        return Err("no library starts at the version this Mac was given".into());
    }
    // Its own signed mark says its number. Anyone's unsigned one could name a high number, which would
    // hide every version after it; without a good mark, 1 hides none.
    let good = Good {
        files: held(repo, &repo.tree(start)?, shipped)?,
        ..described(1, &commit)
    };
    let people = good.people()?;
    let own = |(number, tag): &(u32, String)| {
        let text = repo.tag(tag).unwrap_or_default();
        Mark::read(&text).is_some_and(|m| {
            m.commit == start
                && m.name == format!("{APPROVED}{number}")
                && m.signer(&people).is_some_and(approves)
        })
    };
    let (marks, _) = repo.line(APPROVED, 0);
    let number = marks.iter().find(|m| own(m)).map_or(1, |(n, _)| *n);
    // The commit's own name proves nothing; the list it holds is what the invitation names.
    let owner = people.iter().find(|p| p.role == Role::Owner);
    let author = owner.map(|p| p.login.clone()).unwrap_or_default();
    Ok(Good {
        number,
        author,
        ..good
    })
}

/// Whether `person` may approve at least a part.
pub fn approves(person: &Person) -> bool {
    let part = |part| person.may(Right::Approve(part));
    PARTS.into_iter().any(part)
}

impl Good {
    /// The file `people`, which only counts in the first version.
    pub fn people(&self) -> Result<Vec<Person>, String> {
        people::first(&self.text("people"))
    }

    /// The text of its file `path`, empty when it has none.
    pub fn text(&self, path: &str) -> String {
        let file = self.files.iter().find(|f| f.path == path);
        file.map_or(String::new(), |f| {
            String::from_utf8_lossy(&f.bytes).into_owned()
        })
    }
}

/// What each check needs beside the mark it looks at.
pub struct Checks<'a> {
    pub repo: &'a Repo,
    /// The first version's commit id.
    pub start: &'a str,
    pub roster: &'a Roster,
    pub shipped: &'a [String],
}

impl Checks<'_> {
    /// Every version after the last good one, its number and commit, each checked against the good one
    /// before it.
    pub fn walk(&self, (mut number, mut commit): (u32, String), ledger: Ledger) -> Walked {
        let mut walked = Walked {
            good: Vec::new(),
            refused: Vec::new(),
            ledger,
        };
        let (marks, beyond) = self.repo.line(APPROVED, number);
        for (n, tag) in marks {
            match self.next((number, &commit), &walked.ledger, n, &tag) {
                Ok((good, ledger)) => {
                    (number, commit) = (n, good.commit.clone());
                    walked.good.push(good);
                    walked.ledger = ledger;
                }
                Err(why) => walked.refused.push((n, why)),
            }
        }
        let missing = |n| (n, "a version before it is missing".to_owned());
        walked.refused.extend(beyond.into_iter().map(missing));
        walked
    }

    fn next(
        &self,
        last: (u32, &str),
        ledger: &Ledger,
        number: u32,
        tag: &str,
    ) -> Result<(Good, Ledger), String> {
        let repo = self.repo;
        // 2. Signed by someone who could approve when it was made.
        let text = repo.tag(tag).unwrap_or_default();
        let unsigned = "it is not signed by an approver";
        let mark = Mark::read(&text).ok_or(unsigned)?;
        let by = mark.signer(self.roster.at(number));
        let by = by.filter(|p| approves(p)).ok_or(unsigned)?;
        // 3. For this number.
        if mark.name != format!("{APPROVED}{number}") {
            return Err("its signature is for another version".into());
        }
        // 6. Through the company's repository.
        if !repo.in_main(mark.commit) {
            return Err("it did not go through the company's repository".into());
        }
        let judged = self.judged(last, ledger, number, (mark.commit, mark.message), by);
        judged.map(|(good, ledger)| {
            (
                Good {
                    at: mark.at,
                    ..good
                },
                ledger,
            )
        })
    }

    /// The version `number` that a mark of `by` on `commit` with `message` makes, or why no Mac takes it:
    /// asked by each Mac of a mark, and by an approver's before there is one.
    pub fn judged(
        &self,
        last: (u32, &str),
        ledger: &Ledger,
        number: u32,
        (commit, message): (&str, &str),
        by: &Person,
    ) -> Result<(Good, Ledger), String> {
        let repo = self.repo;
        // An unused old number, signed by someone removed since, cannot bring what came after them.
        let mut newest = self.roster.newest_at(number);
        if newest.any(|c| !repo.follows(commit, c)) {
            return Err("it is newer than a change of roles that came after its number".into());
        }
        let (mut good, ledger) = match message.strip_prefix("take back ") {
            Some(what) => takes_back(repo, last.1, ledger, (number, commit), by, what)?,
            None => {
                let (good, proposals) = self.changed(last, ledger, number, commit, by)?;
                let ledger = ledger.clone().approved(repo, last.1, (number, commit))?;
                (good, ledger.with(proposals))
            }
        };
        // 7. Only what a library may hold.
        good.files = held(repo, &ledger.files(repo, &good.commit)?, self.shipped)?;
        Ok((good, ledger))
    }

    /// Which of the library's people signed `proposal`, by the list that holds for `number`.
    pub fn proposer(&self, proposal: &Proposal, number: u32) -> Result<&Person, String> {
        let known = self.roster.at(number).iter().find(|p| p.id == proposal.by);
        let person = known.filter(|p| p.may(Right::Propose));
        let person = person.ok_or("its author is not one of the library's people")?;
        if !proposal.signed_by(person) {
            return Err(format!("{} did not sign what it changes", person.login));
        }
        Ok(person)
    }

    /// A change that one person wrote and another, `by`, approved, and the proposals in it.
    fn changed(
        &self,
        last: (u32, &str),
        ledger: &Ledger,
        number: u32,
        commit: &str,
        by: &Person,
    ) -> Result<(Good, Vec<String>), String> {
        let repo = self.repo;
        // 4. In a straight line after the last good one.
        let after = || format!("it does not follow version {}", last.0);
        if !repo.follows(last.1, commit) {
            return Err(after());
        }
        let commits = repo.commits(Some(last.1), commit);
        let commits = commits.ok_or_else(after)?;
        if commits.is_empty() || commits.iter().any(|c| c.parents.len() != 1) {
            return Err(after());
        }
        // 5. Each part of it signed by one of the library's people, who is not whoever approves it.
        let (mut authors, mut titles, mut proposals) = (Vec::new(), Vec::new(), Vec::new());
        for commit in commits.iter().rev() {
            let proposal = Proposal::read(repo, self.start, &commit.parents[0], &commit.id)?;
            let author = self.proposer(&proposal, number)?;
            independent(by, author)?;
            let id = proposal.id();
            if ledger.has(&id) || proposals.contains(&id) {
                return Err("it was approved once before".into());
            }
            proposals.push(id);
            let title = proposal.message.lines().next().unwrap_or_default();
            // Another may have set the key that signed it.
            let waits = !author.unconfirmed.is_empty();
            let note = if waits { ", not confirmed yet" } else { "" };
            let author = format!("{}{note}", author.login);
            if !authors.contains(&author) {
                authors.push(author);
            }
            titles.push(title.to_owned());
        }
        // 7. Only what this approver may approve.
        for path in differing(&repo.tree(last.1)?, &repo.tree(commit)?) {
            allowed(by, &path)?;
        }
        let good = Good {
            approver: Some(by.login.clone()),
            author: authors.join(" and "),
            title: short(&titles.join("; ")),
            ..described(number, &commits[0])
        };
        Ok((good, proposals))
    }
}

/// Whether `by` may approve what `author` wrote: never their own, and only the owner what someone
/// wrote whom they added or whose key they set, as that could be themselves again.
pub fn independent(by: &Person, author: &Person) -> Result<(), String> {
    if author.id == by.id {
        return Err(format!("{} approved their own change", by.login));
    }
    if by.role != Role::Owner
        && [&author.added, &author.unconfirmed]
            .iter()
            .any(|all| all.contains(&by.id))
    {
        let (by, author) = (&by.login, &author.login);
        return Err(format!(
            "{by} added {author} or set their key, so someone else approves what {author} changes"
        ));
    }
    Ok(())
}

/// One person's step back: `<item>` and `to <version>`, on the very commit of the last good version.
fn takes_back(
    repo: &Repo,
    last: &str,
    ledger: &Ledger,
    (number, commit): (u32, &str),
    by: &Person,
    what: &str,
) -> Result<(Good, Ledger), String> {
    let odd = "it does not say what it takes back";
    let (name, to) = what.trim_end().split_once("\nto ").ok_or(odd)?;
    let to: u32 = to.parse().map_err(|_| odd)?;
    let whole = ["skills/", "bots/", "vault/"];
    if commit != last || !whole.iter().any(|place| name.starts_with(place)) {
        return Err("it takes back more than one thing of the last version".into());
    }
    if ledger::item(&format!("{name}/x")) != name && ledger::item(name) != name {
        return Err(odd.into());
    }
    allowed(by, name)?;
    let ledger = ledger.clone().taken_back(repo, last, number, (name, to))?;
    let good = Good {
        number,
        commit: last.into(),
        title: format!("{name} is back as it was in version {to}"),
        approver: Some(by.login.clone()),
        ..Good::default()
    };
    Ok((good, ledger))
}

/// Whether `by` may approve a change of `path`.
pub fn allowed(by: &Person, path: &str) -> Result<(), String> {
    let right = roles::needed(path).ok_or("it changes the people, who have marks of their own")?;
    if by.may(right) {
        return Ok(());
    }
    let login = &by.login;
    if by.role_may(right) {
        return Err(format!(
            "{login} is not confirmed yet, and approves nothing until then"
        ));
    }
    let why = roles::refusal(right);
    Err(format!("{login} may not approve {path}: {why}"))
}

/// The paths that differ between two versions, each once and in order: added, changed or gone.
pub fn differing(before: &[Entry], after: &[Entry]) -> Vec<String> {
    let before: HashSet<&Entry> = before.iter().collect();
    let after: HashSet<&Entry> = after.iter().collect();
    let differ = before.symmetric_difference(&after);
    let paths: BTreeSet<String> = differ.map(|e| e.path.clone()).collect();
    paths.into_iter().collect()
}

/// The files `entries` name, when a library may hold them.
pub fn held(repo: &Repo, entries: &[Entry], shipped: &[String]) -> Result<Vec<File>, String> {
    let files = repo.files(entries).ok_or("its files do not read")?;
    content::refusal(&files, shipped).map_or(Ok(files), Err)
}

/// Words from the repository, as a line may show them.
pub fn short(text: &str) -> String {
    crate::shared::text::untrusted::cut(text, 200)
}

/// A version in its newest commit's words.
fn described(number: u32, commit: &Commit) -> Good {
    Good {
        number,
        commit: commit.id.clone(),
        title: short(&commit.subject),
        author: short(&commit.name),
        ..Good::default()
    }
}
