//! `mesa prs` (prs/service.ts `list`): the pull requests of each ready project that need me, read
//! through gh or twg.

pub mod bitbucket;
mod changed;
pub mod github;
pub(in crate::prs) mod kept;
pub mod pr;
mod text;

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::prs::list::pr::{Listed, Pr, Read};
use crate::prs::reach::failure::brief;
use crate::prs::reach::projects::providers;
use crate::prs::reach::provider::{cli_of, probe};
use crate::prs::setup::setup_row;

/// Who I am in `repo` and its open pull requests, each read whatever is kept of it; `None` for a CLI that
/// does not answer in time.
pub fn read(provider: &str, repo: &str) -> Option<Read> {
    match provider {
        "github" => github::read(repo, false),
        _ => bitbucket::read(repo),
    }
}

/// The buckets, most urgent first.
const BUCKETS: [&str; 5] = ["need", "updated", "waiting", "other", "done"];

/// What a person reads when Bitbucket answers that Mesa asked too much.
const WAIT: &str = "Bitbucket asks Mesa to wait. Try again in a minute.";

/// `pr`'s bucket for `me` and its evidence.
fn standing(pr: &Pr, me: &str) -> (&'static str, Value) {
    // A time Date.parse reads apart from the ISO form counts as no evidence.
    crate::prs::queue::bucket::bucket(pr, me).unwrap_or(("other", Value::Null))
}

/// `list`: each project's PRs that need me, most urgent first, and my own open ones, with `--done` also the
/// ones I am through with and with `--mine` my own alone; a CLI not ready is blocked, a read that fails a
/// problem, and one PR that does not read is missing.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let rows = match providers(call, call.values.value("project")) {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    let (all, done) = (call.values.given("all"), call.values.given("done"));
    let mine = call.values.given("mine");
    let shows = |pr: &Pr, me: &str| {
        if pr.author == me {
            return pr.state == "open";
        }
        // A closed one is mine to see when I reviewed it, and one not for me when I left drafts on it.
        let reviewed = pr.state == "open" || pr.reviews.iter().any(|r| r.0 == me);
        let drafted = pr.facts.unsent.is_some_and(|n| n > 0);
        !mine
            && match standing(pr, me).0 {
                "done" => done && reviewed,
                "other" => all || (done && drafted),
                _ => true,
            }
    };
    // Bitbucket's limit is the account's, so once it is met no other project asks.
    let mut waits = false;
    let mut probes: Vec<(&str, Value)> = Vec::new();
    let (mut prs, mut blocked, mut problems) = (Vec::new(), Vec::new(), Vec::new());
    let (mut missing, mut quiet) = (Vec::new(), Vec::new());
    for (name, found, _) in &rows {
        let Some((provider, repo)) = found else {
            continue;
        };
        let at = match probes.iter().position(|(q, _)| q == provider) {
            Some(at) => at,
            None => {
                probes.push((provider, probe(provider)));
                probes.len() - 1
            }
        };
        let state = &probes[at].1;
        if state["state"] != "ready" {
            blocked.push(setup_row(name, Some((provider, state))));
            continue;
        }
        let read = match *provider {
            "bitbucket" => changed::read(&changed::Look {
                call,
                repo,
                done,
                fresh: call.values.given("fresh"),
                waits,
                shows: &shows,
            }),
            _ => github::read(repo, done).map(|read| read.map(|listed| (listed, false))),
        };
        // A CLI that does not answer in time is a timeout problem.
        let read = read.unwrap_or(Err(("timeout", None)));
        let (listed, waited) = match read {
            Ok(read) => read,
            Err((reason, detail)) => {
                let cli = cli_of(provider).0;
                let reason = match brief(detail) {
                    Some(d) => format!("{cli} {reason}: {d}"),
                    None => format!("{cli} {reason}"),
                };
                problems.push(json!({"project": name, "reason": reason}));
                continue;
            }
        };
        let Listed {
            me,
            prs: read,
            missing: left_out,
        } = listed;
        waits |= waited;
        if waited {
            problems.push(json!({"project": name, "reason": WAIT}));
        }
        let mut listed = Vec::new();
        for pr in read {
            if shows(&pr, &me) {
                let (bucket, since) = standing(&pr, &me);
                listed.push((pr, bucket, since));
            }
        }
        if !left_out.is_empty() {
            missing.push(json!({"project": name, "reason": text::could_not_read(&left_out)}));
        } else if listed.is_empty() && !waited {
            quiet.push(name.clone());
        }
        for (pr, bucket, since) in &listed {
            let mut row = json!({"project": name, "provider": provider, "number": pr.number, "title": pr.title, "url": pr.url, "branch": pr.branch, "updatedAt": pr.updated_at, "author": pr.author_name, "bucket": bucket, "since": since,
                "undecided": crate::prs::drafts::findings::count(call, name, &pr.number)});
            let place = crate::prs::queue::place(pr, &me, bucket, since);
            if let (Some(row), Value::Object(place)) = (row.as_object_mut(), place) {
                row.extend(place);
            }
            prs.push(row);
        }
    }
    quiet.sort_by(|a, b| crate::shared::text::collate::js_cmp(a, b));
    let rank = |b: &Value| BUCKETS.iter().position(|k| b["bucket"] == *k);
    prs.sort_by(|a, b| {
        rank(a).cmp(&rank(b)).then_with(|| {
            let (x, y) = (b["updatedAt"].as_str(), a["updatedAt"].as_str());
            crate::shared::text::collate::locale_cmp(x.unwrap_or_default(), y.unwrap_or_default())
        })
    });
    let none = match mine {
        true => "You have no open pull requests.",
        false => "No pull requests need you.",
    };
    let text = text::text(&prs, &blocked, &[&problems[..], &missing].concat(), none);
    let mut data = json!({"prs": prs, "blocked": blocked, "problems": problems, "quiet": quiet});
    if !missing.is_empty() {
        data["missing"] = json!(missing);
    }
    Some(say_data(call.json, &data, &text))
}
