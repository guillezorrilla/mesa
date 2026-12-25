//! One project's part of the list: its rows, or what it needs before Mesa can read them.

use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::prs::list::pr::{Listed, Pr};
use crate::prs::list::{changed, github, text};
use crate::prs::reach::asked::Asked;
use crate::prs::reach::failure::{ReadFailure, brief};
use crate::prs::reach::provider::cli_of;
use crate::prs::setup::setup_row;

/// What a person reads when Bitbucket answers that Mesa asked too much.
const WAIT: &str = "Bitbucket asks Mesa to wait. Try again in a minute.";

/// What one `mesa prs` lists, and what its projects share.
pub(super) struct Look<'a> {
    pub call: &'a Call,
    /// The open ones that are not for me too.
    pub all: bool,
    /// The ones I am through with too.
    pub done: bool,
    /// Only my own.
    pub mine: bool,
    pub asked: Asked,
    /// Whether Bitbucket asked Mesa to wait.
    pub waits: AtomicBool,
}

impl Look<'_> {
    fn shows(&self, pr: &Pr, me: &str) -> bool {
        if pr.author == me {
            return pr.state == "open";
        }
        // A closed one is mine to see when I reviewed it, and one not for me when I left drafts on it.
        let reviewed = pr.state == "open" || pr.reviews.iter().any(|r| r.0 == me);
        let drafted = pr.facts.unsent.is_some_and(|n| n > 0);
        !self.mine
            && match standing(pr, me).0 {
                "done" => self.done && reviewed,
                "other" => self.all || (self.done && drafted),
                _ => true,
            }
    }

    /// `{prs, blocked, problems, missing, quiet}` of project `name`: a CLI not ready is blocked, a read
    /// that fails a problem, and a pull request that does not read is missing.
    pub fn project(&self, name: &str, provider: &str, repo: &str) -> Value {
        let (listed, waited) = match self.read(provider, repo) {
            Ok(read) => read,
            Err(failure) => return self.failed(name, provider, failure),
        };
        let Listed { me, prs, missing } = listed;
        let shown = prs.iter().filter(|pr| self.shows(pr, &me));
        let rows: Vec<Value> = shown.map(|pr| self.row(name, provider, pr, &me)).collect();
        let quiet = rows.is_empty() && missing.is_empty() && !waited;
        let problems = waited.then(|| json!({"project": name, "reason": WAIT}));
        let missing = (!missing.is_empty())
            .then(|| json!({"project": name, "reason": text::could_not_read(&missing)}));
        json!({"prs": rows, "problems": Vec::from_iter(problems), "missing": Vec::from_iter(missing),
            "quiet": Vec::from_iter(quiet.then_some(name))})
    }

    fn read(&self, provider: &str, repo: &str) -> Result<(Listed, bool), ReadFailure> {
        let read = match provider {
            "bitbucket" => changed::read(&changed::Look {
                call: self.call,
                repo,
                done: self.done,
                fresh: self.call.values.given("fresh"),
                waits: &self.waits,
                asked: &self.asked,
                shows: &|pr, me| self.shows(pr, me),
            }),
            _ => github::read(repo, self.done).map(|read| read.map(|listed| (listed, false))),
        };
        // A CLI that does not answer in time is a timeout problem.
        read.unwrap_or(Err(("timeout", None)))
    }

    fn failed(&self, name: &str, provider: &str, (reason, detail): ReadFailure) -> Value {
        let state = self.asked.state(provider);
        if state["state"] != "ready" {
            return json!({"blocked": [setup_row(name, Some((provider, state)))]});
        }
        let cli = cli_of(provider).0;
        let reason = match brief(detail) {
            Some(d) => format!("{cli} {reason}: {d}"),
            None => format!("{cli} {reason}"),
        };
        json!({"problems": [{"project": name, "reason": reason}]})
    }

    fn row(&self, name: &str, provider: &str, pr: &Pr, me: &str) -> Value {
        let (bucket, since) = standing(pr, me);
        let undecided = crate::prs::drafts::findings::count(self.call, name, &pr.number);
        let mut row = json!({"project": name, "provider": provider, "number": pr.number, "title": pr.title,
            "url": pr.url, "branch": pr.branch, "updatedAt": pr.updated_at, "author": pr.author_name,
            "bucket": bucket, "since": since, "undecided": undecided});
        let place = crate::prs::queue::place(pr, me, bucket, &since);
        if let (Some(row), Value::Object(place)) = (row.as_object_mut(), place) {
            row.extend(place);
        }
        row
    }
}

/// `pr`'s bucket for `me` and its evidence.
fn standing(pr: &Pr, me: &str) -> (&'static str, Value) {
    // A time Date.parse reads apart from the ISO form counts as no evidence.
    crate::prs::queue::bucket::bucket(pr, me).unwrap_or(("other", Value::Null))
}
