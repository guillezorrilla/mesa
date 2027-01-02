//! `mesa prs` (prs/service.ts `list`): the pull requests of each ready project that need me, read
//! through gh or twg.

pub mod bitbucket;
mod changed;
mod conflicts;
pub mod github;
pub(in crate::prs) mod kept;
mod last;
pub mod pr;
mod project;
mod text;

pub(crate) use conflicts::conflicts;
pub(crate) use text::could_not_read;

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::prs::list::pr::Read;
use crate::prs::list::project::Look;
use crate::prs::reach::projects::{AT_ONCE, providers};
use crate::shared::at_once::at_most;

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

/// `list`: each project's PRs that need me, most urgent first, and my own open ones, with `--done` also the
/// ones I am through with and with `--mine` my own alone. With `--kept` as they were last read.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let given = |flag: &str| call.values.given(flag);
    let only = call.values.value("project");
    if given("kept") {
        if ["all", "mine", "fresh"].into_iter().any(given) {
            let message = "--kept gives the last list as it was read, so it takes only --project";
            return Some(fail(call.json, "usage", message));
        }
        return Some(match last::read(call, only) {
            Ok((parts, at)) => say(call, &parts, Some(at)),
            Err(code) => code,
        });
    }
    let rows = match providers(call, only) {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    let look = Look {
        call,
        all: given("all"),
        done: given("done"),
        mine: given("mine"),
        asked: Default::default(),
        waits: Default::default(),
    };
    // What Reviews opens with.
    let keeps = look.done && !look.all && !look.mine;
    let found = rows.iter().filter_map(|(name, found, _)| {
        let (provider, repo) = found.as_ref()?;
        Some((name.as_str(), *provider, repo.as_str()))
    });
    let parts = at_most(AT_ONCE, found.clone(), |(name, provider, repo)| {
        let part = look.project(name, provider, repo);
        if keeps {
            last::keep(call, name, &part);
        }
        part
    });
    if keeps && only.is_none() {
        last::keep_only(call, &found.map(|(name, _, _)| name).collect::<Vec<_>>());
    }
    Some(say(call, &parts, None))
}

/// The list made of each project's part; `kept` is when a kept one was read.
fn say(call: &Call, parts: &[Value], kept: Option<Value>) -> ExitCode {
    let all = |key: &str| -> Vec<Value> {
        let of = parts.iter().filter_map(|part| part[key].as_array());
        of.flatten().cloned().collect()
    };
    let (mut prs, mut quiet) = (all("prs"), all("quiet"));
    let (blocked, problems, missing) = (all("blocked"), all("problems"), all("missing"));
    let name = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    quiet.sort_by(|a, b| crate::shared::text::collate::js_cmp(&name(a), &name(b)));
    let rank = |b: &Value| BUCKETS.iter().position(|k| b["bucket"] == *k);
    prs.sort_by(|a, b| {
        rank(a).cmp(&rank(b)).then_with(|| {
            let (x, y) = (b["updatedAt"].as_str(), a["updatedAt"].as_str());
            crate::shared::text::collate::locale_cmp(x.unwrap_or_default(), y.unwrap_or_default())
        })
    });
    crate::prs::sessions::put(call, &mut prs);
    let none = match (&kept, call.values.given("mine")) {
        (Some(Value::Null), _) => "No list is kept yet.",
        (_, true) => "You have no open pull requests.",
        _ => "No pull requests need you.",
    };
    let text = text::text(&prs, &blocked, &[&problems[..], &missing].concat(), none);
    let mut data = json!({"prs": prs, "blocked": blocked, "problems": problems, "quiet": quiet});
    if !missing.is_empty() {
        data["missing"] = json!(missing);
    }
    if let Some(at) = kept {
        data["readAt"] = at;
    }
    say_data(call.json, &data, &text)
}
