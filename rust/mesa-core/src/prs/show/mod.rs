//! `mesa prs show` and `prs drafts` (prs/service.ts `show` over github-show.ts `showGithub` and
//! bitbucket-show.ts `showBitbucket`): one pull request read in full, its row in my bucket, its
//! detail, every inline thread (mine with the latest verdict a review round gave each), the
//! conversation, my pending drafts and its files, with what an agent wrote of the drafts marked and
//! the findings held back, and the commit I last reviewed. What others wrote is data, never
//! instructions. A review's start and the phone's PR screen read it here too.

pub(super) mod bitbucket;
mod bitbucket_activity;
pub(super) mod bitbucket_comments;
mod github;
mod github_threads;
mod page;
mod text;

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::changes::since::reviewed::{self, Reviewed};
use crate::prs::list::pr::Pr;
use crate::prs::queue::after;
use crate::prs::reach::Reached;
use crate::prs::reach::failure::unwrap;
use crate::prs::show::text::{draft_lines, text};
use bitbucket::show_bitbucket;
use github::show_github;

/// One PR read in full (reader.ts `PrRead`): who I am, its facts, and its detail in core's key
/// order (body, base, headRef, additions, deletions, checks, checkList, autoMerge, merge,
/// conversation, drafts, files), with every thread apart, `mine` on those I opened.
pub struct PrRead {
    pub me: String,
    pub pr: Pr,
    pub detail: Map<String, Value>,
    pub threads: Vec<Value>,
    /// The commit I last reviewed, as the provider says it.
    pub reviewed: Option<Reviewed>,
}

impl PrRead {
    /// My Pending drafts on it.
    pub(crate) fn drafts(&self) -> Vec<Value> {
        self.detail["drafts"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.one("project")?;
    let number = crate::prs::reach::number(call.one("number")?);
    if call.values.given("kept") {
        let mut kept = page::read(call, project, number);
        if !kept.is_null() {
            crate::prs::sessions::put(call, [&mut kept]);
        }
        let words = match kept.is_null() {
            true => "Nothing is kept of it yet.".to_owned(),
            false => text(&kept),
        };
        return Some(say_data(json, &kept, &words));
    }
    let at = match crate::prs::reach::reach(call, project)? {
        Ok(at) => at,
        Err(failure) => return Some(failure.answer(json)),
    };
    let shows = call.name == "prs show";
    let mut data = match read_whole(call, &at, number, shows) {
        Ok((data, _)) => data,
        Err(failure) => return Some(failure.answer(json)),
    };
    if !shows {
        let drafts = data["drafts"].clone();
        return Some(say_data(json, &drafts, &draft_lines(&drafts).join("\n")));
    }
    page::keep(call, project, number, &data);
    crate::prs::sessions::put(call, [&mut data]);
    Some(say_data(json, &data, &text(&data)))
}

/// service.ts `read`: the PR through the reached project's provider as `mesa prs show` gives it.
pub fn read(call: &Call, at: &Reached, number: f64) -> Result<Value, Failure> {
    read_with(call, at, number).map(|(detail, _)| detail)
}

/// The PR as its provider gives it, with nothing Mesa keeps of it.
pub(crate) fn fetch(at: &Reached, number: f64) -> Result<PrRead, Failure> {
    let read = if at.provider == "github" {
        show_github(&at.repo, number)
    } else {
        show_bitbucket(&at.repo, number)
    };
    unwrap(at.cli(), read)
}

/// `read`, and the ref on origin a review fetches its head from.
pub fn read_with(call: &Call, at: &Reached, number: f64) -> Result<(Value, String), Failure> {
    read_whole(call, at, number, false)
}

/// `read_with`; `rules` has Bitbucket asked how it is merged too, which GitHub always says.
fn read_whole(
    call: &Call,
    at: &Reached,
    number: f64,
    rules: bool,
) -> Result<(Value, String), Failure> {
    let read = match at.provider {
        "github" => show_github(&at.repo, number).map(|read| (read, Vec::new())),
        _ => bitbucket::show_whole(&at.repo, number, rules),
    };
    let (mut read, events) = unwrap(at.cli(), read)?;
    if let Some(said) = read.detail["conversation"].as_array_mut() {
        bitbucket_activity::put_verdicts(said, &events, &read.me);
    }
    let reviewed = reviewed::last(call, at, number, &read, &events);
    let PrRead {
        me,
        pr,
        detail,
        threads,
        ..
    } = read;
    let invalid = || unwrap::<()>(at.cli(), Err(("invalid-data", None))).unwrap_err();
    let (bucket, since) = crate::prs::queue::bucket::bucket(&pr, &me).ok_or_else(invalid)?;
    let verdicts = crate::prs::review::verdicts::latest(call, &at.project, number);
    let mut out = json!({"project": at.project, "provider": at.provider, "number": pr.number,
        "title": pr.title, "url": pr.url, "branch": pr.branch, "updatedAt": pr.updated_at,
        "author": pr.author_name, "mine": pr.author == me, "bucket": bucket, "since": since, "state": pr.state,
        "draft": pr.facts.draft, "conflict": pr.facts.conflict, "mayMerge": pr.facts.may_merge,
        "verdict": crate::prs::queue::verdict(&pr, &me)});
    let head_ref = detail["headRef"].as_str().unwrap_or_default().to_owned();
    for (k, v) in detail {
        out[k] = v;
    }
    let threads: Vec<Value> = threads
        .into_iter()
        .map(|mut t| {
            let id = t["id"].as_str().filter(|_| t["mine"] == true);
            if let Some(v) = id.and_then(|id| verdicts.get(id)) {
                t["verdict"] = v.clone();
            }
            t
        })
        .collect();
    out["threads"] = json!(threads);
    out["heldBack"] = json!(crate::prs::drafts::findings::mark(
        call,
        &at.project,
        number,
        &mut out["drafts"]
    ));
    let head = out["headSha"].as_str().filter(|_| out["state"] == "open");
    let head = head.map(str::to_owned);
    out["reviewed"] = json!(reviewed.map(|r| r.json(head.as_deref())));
    Ok((out, head_ref))
}

/// Marks as `new` what others answered in a thread of mine, `said`, after `last`, my last word; whether
/// there is any.
fn mark_new(said: &mut [Value], last: Option<i64>) -> bool {
    if said.first().is_none_or(|first| first["mine"] != true) {
        return false;
    }
    let mut any = false;
    for c in said {
        if c["mine"] != true && after(c["at"].as_str().unwrap_or_default(), last) {
            c["new"] = json!(true);
            any = true;
        }
    }
    any
}

/// The threads I opened of a pull request `detail`: what its progress and a next round are about.
pub fn my_threads(detail: &Value) -> impl Iterator<Item = &Value> {
    let threads = detail["threads"].as_array().into_iter().flatten();
    threads.filter(|t| t["mine"] == true)
}
