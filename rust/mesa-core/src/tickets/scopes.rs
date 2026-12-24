//! `mesa tickets scopes`: what a list of tickets is narrowed to in each tracker, a Jira project, a
//! GitHub repo, a ClickUp Space or a Linear team, every tracker read at the same time.

use std::process::ExitCode;
use std::time::Instant;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::schema::js_trim;
use crate::sources::fetch::Sources;
use crate::tickets::across::{LIMIT, answered, failed, places, started};
use crate::tickets::service::{UNREAD, lines_or};
use crate::tickets::{clickup, github, jira, linear, views};

/// As many as GitHub's and Linear's reads list at most.
const REPOS: usize = 1000;
const TEAMS: usize = 100;

/// Whether `scope`'s name or key holds `words`, in lower case.
fn holds(scope: &Value, words: &str) -> bool {
    ["name", "key"].iter().any(|key| {
        let text = scope[key].as_str().unwrap_or_default();
        text.to_lowercase().contains(words)
    })
}

/// `tracker`'s entry: its scopes, and why some are missing.
fn read(src: &Sources, tracker: &str, search: &str) -> Value {
    let mut entry = json!({"tracker": tracker, "scopes": [], "more": false});
    let sites = match places(src, tracker) {
        Ok(sites) => sites,
        Err(failure) => {
            failed(&mut entry, &failure);
            return entry;
        }
    };
    let mut scopes = Vec::new();
    let mut more = false;
    let mut add = |found: Option<Result<(Vec<Value>, bool), Failure>>| match found {
        Some(Ok((found, cut))) => {
            scopes.extend(found);
            more |= cut;
        }
        Some(Err(failure)) => failed(&mut entry, &failure),
        None => failed(&mut entry, &Failure::internal(UNREAD)),
    };
    match tracker {
        "jira" => sites
            .iter()
            .for_each(|site| add(jira::scopes(src, site, Some(search)))),
        "clickup" => sites
            .iter()
            .for_each(|site| add(clickup::scopes(src, site).map(|r| r.map(|all| (all, false))))),
        "github" => add(github::github_repos(src).map(|r| {
            r.map(|all| {
                let scopes = all.iter().map(|repo| github::scope(&repo["fullName"]));
                (scopes.collect(), all.len() >= REPOS)
            })
        })),
        _ => add(linear::teams(src)
            .map(|r| r.map(|all| (all.iter().map(linear::scope).collect(), all.len() >= TEAMS)))),
    }
    // Jira searched its own, so that one past its first pages is found.
    if tracker != "jira" {
        let words = search.to_lowercase();
        scopes.retain(|scope| holds(scope, &words));
    }
    entry["scopes"] = json!(scopes);
    entry["more"] = json!(more);
    entry
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(list(call).unwrap_or_else(|code| code))
}

fn list(call: &Call) -> Result<ExitCode, ExitCode> {
    crate::profile::config::loaded(call)?;
    let only = match call.values.value("tracker") {
        Some(id) => Some(views::provider_of(call.json, id)?),
        None => None,
    };
    let trackers = views::PROVIDERS.iter().map(|(id, _)| *id);
    let trackers: Vec<&'static str> = trackers
        .filter(|id| only.is_none_or(|only| only == *id))
        .collect();
    let search = js_trim(call.values.value("search").unwrap_or_default());
    let jobs = trackers.iter().map(|&tracker| {
        let src = Sources::of(call).expect("INFALLIBLE: Sources::of always gives the profile's");
        let search = search.to_owned();
        move || read(&src, tracker, &search)
    });
    let until = Instant::now() + LIMIT;
    let heard = started(jobs.collect());
    let entries = answered(&heard, trackers.len(), until);
    let mut lines = Vec::new();
    let mut data = Vec::new();
    for (tracker, entry) in trackers.iter().zip(entries) {
        let name = views::provider_name(tracker);
        let entry = entry.unwrap_or_else(|why| {
            json!({"tracker": tracker, "scopes": [], "more": false, "error": format!("{name}: {why}")})
        });
        for scope in entry["scopes"].as_array().into_iter().flatten() {
            let text = |key: &str| scope[key].as_str().unwrap_or_default();
            lines.push(format!("{}  {}", text("id"), text("name")));
        }
        if let Some(error) = entry["error"].as_str() {
            lines.push(format!("{name}: {error}"));
        }
        if entry["more"] == true {
            lines.push(format!(
                "{name}: more than these; narrow them with --search"
            ));
        }
        data.push(entry);
    }
    let text = lines_or(lines, "No scopes.");
    Ok(say_data(call.json, &json!({"trackers": data}), &text))
}
