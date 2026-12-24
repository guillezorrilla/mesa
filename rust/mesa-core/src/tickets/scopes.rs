//! `mesa tickets scopes`: what a list of tickets is narrowed to in each tracker, a Jira project, a
//! GitHub repo, a ClickUp Space or a Linear team, every tracker read at the same time; and with --in
//! what one of them holds, such as a Jira project's boards and a board's sprints.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::shared::formats::schema::js_trim;
use crate::sources::fetch::Sources;
use crate::tickets::scope_id::ScopeId;
use crate::tickets::service::{UNREAD, lines_or};
use crate::tickets::together::{Reads, chosen, failed, places};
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

/// What one tracker is asked for.
struct Ask {
    tracker: &'static str,
    search: String,
    /// The scope to look in, for the ones it holds.
    within: Option<ScopeId>,
}

/// One tracker's entry: its scopes, and why some are missing.
fn read(src: &Sources, ask: &Ask) -> Value {
    let (tracker, search) = (ask.tracker, ask.search.as_str());
    let mut entry = json!({"tracker": tracker, "scopes": [], "more": false});
    let mut sites = match places(src, tracker) {
        Ok(sites) => sites,
        Err(failure) => {
            failed(&mut entry, &failure, None);
            return entry;
        }
    };
    if let Some(scope) = &ask.within
        && ["jira", "clickup"].contains(&tracker)
    {
        sites.retain(|site| site["id"] == scope.place.as_str());
        if sites.is_empty() {
            let gone = Failure::usage("the connection does not reach that scope's site");
            failed(&mut entry, &gone, None);
            return entry;
        }
    }
    let mut scopes = Vec::new();
    let mut more = false;
    let several = sites.len() > 1;
    type Found = Option<Result<(Vec<Value>, bool), Failure>>;
    let mut add = |site: &Value, found: Found| match found
        .unwrap_or_else(|| Err(Failure::internal(UNREAD)))
    {
        Ok((found, cut)) => {
            scopes.extend(found);
            more |= cut;
        }
        Err(failure) => failed(&mut entry, &failure, several.then_some(site)),
    };
    let whole = |all: Vec<Value>| (all, false);
    match (tracker, &ask.within) {
        ("jira", Some(scope)) => add(&sites[0], jira::scopes_in(src, &sites[0], scope, search)),
        ("clickup", Some(scope)) => add(
            &sites[0],
            clickup::scopes_in(src, &sites[0], scope).map(|r| r.map(whole)),
        ),
        ("linear", Some(scope)) => add(&sites[0], linear::scopes_in(src, scope)),
        // A repo holds no other scope.
        (_, Some(_)) => {}
        ("jira", None) => sites
            .iter()
            .for_each(|site| add(site, jira::scopes(src, site, Some(search)))),
        ("clickup", None) => sites
            .iter()
            .for_each(|site| add(site, clickup::scopes(src, site).map(|r| r.map(whole)))),
        ("github", None) => add(
            &sites[0],
            github::github_repos(src).map(|r| {
                r.map(|all| {
                    let scopes = all.iter().map(|repo| github::scope(&repo["fullName"]));
                    (scopes.collect(), all.len() >= REPOS)
                })
            }),
        ),
        _ => add(
            &sites[0],
            linear::teams(src).map(|r| {
                r.map(|all| (all.iter().map(linear::scope).collect(), all.len() >= TEAMS))
            }),
        ),
    }
    // Jira searched its own projects and boards, so that one past its first pages is found.
    let sprints = ask.within.as_ref().is_some_and(|s| s.kind == "board");
    if tracker != "jira" || sprints {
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
    let flag = |name: &str| call.values.value(name).filter(|v| !v.is_empty());
    let mut only = match flag("tracker") {
        Some(id) => Some(views::provider_of(call.json, id)?),
        None => None,
    };
    let within = match flag("in") {
        Some(given) => {
            let scope = ScopeId::parse(given)
                .filter(|scope| only.is_none_or(|only| only == scope.tracker))
                .ok_or_else(|| {
                    let message =
                        format!("{given} is not a scope's id there; see mesa tickets scopes");
                    usage_error(call.json, &message)
                })?;
            only = Some(scope.tracker);
            Some(scope)
        }
        None => None,
    };
    let search = js_trim(call.values.value("search").unwrap_or_default());
    let asks = chosen(only).into_iter().map(|tracker| {
        let ask = Ask {
            tracker,
            search: search.to_owned(),
            within: within.clone(),
        };
        (tracker, ask)
    });
    let reads = Reads::start(call, asks.collect(), read);
    let mut lines = Vec::new();
    let mut data = Vec::new();
    for (tracker, entry) in reads.finish() {
        let name = views::provider_name(tracker);
        let entry = entry.unwrap_or_else(
            |error| json!({"tracker": tracker, "scopes": [], "more": false, "error": error}),
        );
        for scope in entry["scopes"].as_array().into_iter().flatten() {
            let text = |key: &str| scope[key].as_str().unwrap_or_default();
            lines.push(format!("{}  {}", text("id"), text("name")));
        }
        if let Some(error) = entry["error"].as_str() {
            lines.push(format!("{name}: {error}"));
        }
        if entry["more"] == true {
            lines.push(format!("{name}: more than these"));
        }
        data.push(entry);
    }
    let text = lines_or(lines, "No scopes.");
    Ok(say_data(call.json, &json!({"trackers": data}), &text))
}
