//! The library as this person changes it: looked at now, each change of its people checked here first by
//! the rules every Mac goes by, signed with a touch, sent, and taken by this Mac like any other's.

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::host::{self, Account, Refusal};
use crate::library::people::role_marks::Roster;
use crate::library::people::{self, Person, role_change};
use crate::library::place::{Place, State};
use crate::library::proposals::proposal::Proposal;
use crate::library::repo::{APPROVED, ROLES, Repo};
use crate::library::signing::own_key::OwnKey;
use crate::library::versions::check::{self, Checks, Good};
use crate::library::versions::ledger::Ledger;
use crate::library::way::Way;

pub struct Desk {
    pub state: State,
    pub at: host::Place,
    pub me: Account,
    pub roster: Roster,
    pub key: OwnKey,
    pub repo: Repo,
}

/// The newest good version, and the number the next mark has.
pub struct Standing {
    pub number: u32,
    pub commit: String,
    pub ledger: Ledger,
    pub next: u32,
    pub shipped: Vec<String>,
    /// Every good version, the first one first.
    pub versions: Vec<Good>,
}

impl Standing {
    pub fn last(&self) -> (u32, &str) {
        (self.number, &self.commit)
    }
}

/// The host's own words for what it did not do.
pub fn failed(refusal: Refusal) -> Failure {
    Failure::internal(format!("{}: {}", refusal.host.name(), refusal.said))
}

impl Desk {
    pub fn open(call: &Call) -> Result<Desk, Failure> {
        let place = Place::here(call);
        let state = place.require()?;
        let at = host::place(&state.url).map_err(Failure::usage)?;
        let me = at.host.me().map_err(failed)?;
        let repo = crate::library::versions::take::copy(&place)?;
        let unread = |why| Failure::internal(format!("the library could not be looked at: {why}"));
        repo.fetch(&state.url).map_err(unread)?;
        let roster = match state.way {
            Way::Signed => {
                crate::library::versions::take::roster(&repo, &state.start).map_err(unread)?
            }
            Way::PullRequests => Roster::default(),
        };
        let key = OwnKey::here(call);
        Ok(Desk {
            state,
            at,
            me,
            roster,
            key,
            repo,
        })
    }

    pub fn mine(&self) -> Option<&Person> {
        self.roster.now().iter().find(|p| p.id == self.me.id)
    }

    pub fn person(&self, login: &str) -> Result<&Person, Failure> {
        let mut all = self.roster.now().iter();
        all.find(|p| p.login.eq_ignore_ascii_case(login))
            .ok_or_else(|| {
                let message = format!("{login} is not one of {}'s people", self.state.name);
                Failure::new("not_found", message)
            })
    }

    pub fn login(&self, id: &str) -> String {
        let all = self.roster.now().iter().chain(&self.roster.gone);
        all.clone()
            .find(|p| p.id == id)
            .map_or(id, |p| &p.login)
            .to_owned()
    }

    /// Everyone as now, but `id` made what `change` makes of them, or gone.
    pub fn with(&self, id: &str, change: impl FnOnce(Person) -> Option<Person>) -> Vec<Person> {
        let mut all = self.roster.now().to_vec();
        if let Some(at) = all.iter().position(|p| p.id == id) {
            match change(all[at].clone()) {
                Some(person) => all[at] = person,
                None => drop(all.remove(at)),
            }
        }
        all
    }

    /// `after` as this person has to write it, or why they may not.
    pub fn allowed(&self, after: Vec<Person>) -> Result<Vec<Person>, String> {
        let before = (self.roster.now(), &self.roster.gone[..]);
        let after = role_change::recorded(before, after, &self.me.id);
        match role_change::refused(before, &after, &self.me.id) {
            Some(why) => Err(why),
            // What this Mac writes is what every Mac reads.
            None => people::read(&people::written(&after)),
        }
    }

    /// The library as its marks alone have it, from the first version on: what a person signs does not
    /// rest on what this Mac wrote down.
    pub fn standing(&self) -> Result<Standing, Failure> {
        let unread = |why| Failure::internal(format!("the library does not read: {why}"));
        let first = check::first(&self.repo, &self.state.start, &[]).map_err(unread)?;
        let shipped = crate::skills::service::shipped()?;
        let start = (first.number, first.commit.clone());
        let ledger = Ledger::start(first.number, &first.commit);
        let mut walked = self.checks(&shipped).walk(start, ledger);
        walked.good.insert(0, first);
        let versions = walked.good;
        let last = &versions[versions.len() - 1];
        let newest = self.repo.line(APPROVED, last.number).0;
        Ok(Standing {
            next: newest.last().map_or(last.number, |(n, _)| *n) + 1,
            number: last.number,
            commit: last.commit.clone(),
            ledger: walked.ledger,
            shipped,
            versions,
        })
    }

    pub fn checks<'a>(&'a self, shipped: &'a [String]) -> Checks<'a> {
        Checks {
            repo: &self.repo,
            start: &self.state.start,
            roster: &self.roster,
            shipped,
        }
    }

    /// This person, when the library has them.
    pub fn one_of(&self) -> Result<&Person, Failure> {
        self.mine().ok_or_else(|| {
            Failure::usage(format!("you are not one of {}'s people", self.state.name))
        })
    }

    /// This person, whose key is on this Mac; the words for one who cannot sign here.
    pub fn signer(&self) -> Result<&Person, Failure> {
        let known = self.key.public()?;
        let mine = self.mine().filter(|p| known.is_some() && p.key == known);
        mine.ok_or_else(|| {
            let message = "this Mac's key is not the one the library has for you; make one with mesa library key --new, and have it accepted";
            Failure::usage(message)
        })
    }

    /// Refuses to end what `person`'s key says while a merged change of theirs has no signature: no Mac
    /// could take it, or any version after it.
    pub fn none_unsigned(&self, call: &Call, person: &Person) -> Result<(), Failure> {
        let at = self.standing()?;
        let main = self.repo.main().unwrap_or_default();
        let merged = self
            .repo
            .commits(Some(&at.commit), &main)
            .unwrap_or_default();
        let theirs = merged.iter().any(|c| {
            let parent = c.parents.first().map_or("", String::as_str);
            let read = Proposal::read(&self.repo, &self.state.start, parent, &c.id);
            read.is_ok_and(|p| p.by == person.id && p.signed_by(person))
        });
        if !theirs || call.values.given("anyway") {
            return Ok(());
        }
        let message = format!(
            "a change by {0} is merged and not signed yet. Without {0}'s key no Mac could take it, or any later version. Look at it first, with mesa library proposals; if {0} must go at once, add --anyway, and start the library again after.",
            person.login
        );
        Err(Failure::usage(message))
    }

    /// `after` the library's people from now on, on this Mac too: what that did, in words.
    pub fn change(&self, call: &Call, after: Vec<Person>) -> Result<Vec<String>, Failure> {
        let after = self.allowed(after).map_err(Failure::usage)?;
        self.signer()?;
        let (number, message) = self.roster.next(&self.repo, &after);
        let name = format!("{ROLES}{number}");
        self.mark(&name, &self.state.start, &message)?;
        let state = crate::library::versions::take::take(call)?;
        if state.roles < number {
            let why: Vec<String> = state.refused.iter().map(|r| r.words()).collect();
            let message = format!(
                "it was sent, and this Mac did not take it: {}",
                why.join("; ")
            );
            return Err(Failure::internal(message));
        }
        crate::library::audit::roles(call, self.roster.now(), &after);
        Ok(role_change::told(self.roster.now(), &after, &self.me.login))
    }

    /// The mark `name` on `commit`, signed with a touch and sent.
    pub fn mark(&self, name: &str, commit: &str, message: &str) -> Result<(), Failure> {
        let (login, address) = (&self.me.login, self.me.address());
        let at = crate::shared::state::now_ms() / 1000;
        let text = format!(
            "object {commit}\ntype commit\ntag {name}\ntagger {login} <{address}> {at} +0000\n\n{message}"
        );
        let signature = self.key.sign(&text, "git")?;
        let kept = self.repo.keep_tag(&format!("{text}{signature}"));
        let tag = kept.ok_or_else(|| Failure::internal("git could not keep the mark"))?;
        let sent = self
            .repo
            .send(&self.state.url, &tag, &format!("refs/tags/{name}"));
        sent.map_err(|why| {
            let message = format!("your signature did not arrive: GitHub did not take it, or someone changed the library in this moment; try again. {why}");
            Failure::internal(message)
        })
    }
}
