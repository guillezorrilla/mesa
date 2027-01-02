//! A bot kept to its projects changes only their tickets: those of a project's own repository and
//! those its followed views list. An import does not count, as the bot can make one itself.

use std::path::Path;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sources::fetch::Sources;
use crate::tickets::service::{finished, provider_page};
use crate::tickets::{clickup, jira, views};

/// The most pages read of one view before its ticket counts as not in it.
/// shortcut: a ticket past them is refused; ask each tracker for the one ticket if a view is that long.
const PAGES: usize = 10;

/// Refuses the bot whose session runs this mesa a change of ticket `key` that is of none of its projects.
pub(super) fn check(
    call: &Call,
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
) -> Result<(), Failure> {
    match crate::bots::projects::kept_caller(call)? {
        Some(bot) => keep(call, src, &bot, "change", provider, key, at),
        None => Ok(()),
    }
}

/// Refuses `bot` to do `what` with ticket `key` when it is kept to its projects and that is of none.
pub(super) fn keep(
    call: &Call,
    src: &Sources,
    bot: &Value,
    what: &str,
    provider: &str,
    key: &str,
    at: Option<&str>,
) -> Result<(), Failure> {
    if !crate::bots::projects::only(bot) {
        return Ok(());
    }
    let projects = crate::bots::projects::of(bot);
    if is_own(call, provider, key, &projects)?
        || is_listed(call, src, provider, key, at, &projects)?
    {
        return Ok(());
    }
    let what =
        format!("{what} {key}, which is of none of them: no ticket view they follow lists it");
    Err(crate::bots::projects::outside(bot, &what))
}

/// Whether the ticket is in the GitHub repository of one of `projects`.
fn is_own(call: &Call, provider: &str, key: &str, projects: &[&str]) -> Result<bool, Failure> {
    if provider != "github" {
        return Ok(false);
    }
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&registry))?;
    let of = key.split('#').next().unwrap_or_default();
    Ok(projects.iter().any(|project| {
        let entry = registry.iter().find(|e| e["name"] == *project);
        let path = entry.and_then(|e| e["path"].as_str());
        crate::automations::triggers::forges::forge_of(path)
            .is_some_and(|(forge, repo)| forge == "github" && of.eq_ignore_ascii_case(&repo))
    }))
}

/// Whether a view one of `projects` follows lists the ticket, whoever has it and though it is done.
fn is_listed(
    call: &Call,
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
    projects: &[&str],
) -> Result<bool, Failure> {
    let tickets = views::loaded(call)?;
    let mut all: Vec<Value> = Vec::new();
    for view in projects.iter().flat_map(|p| views::followed(&tickets, p)) {
        if view["provider"] == provider && !all.contains(&view) {
            all.push(view);
        }
    }
    if provider == "github" {
        let of = key.split('#').next().unwrap_or_default();
        let repo = |view: &Value| {
            view["repo"]
                .as_str()
                .is_some_and(|r| r.eq_ignore_ascii_case(of))
        };
        return Ok(all.iter().any(repo));
    }
    if all.is_empty() {
        return Ok(false);
    }
    // The same key can be in two sites, and the change goes to one.
    let place = match provider {
        "jira" => Some(("site", finished(jira::site_of(src, at))?["id"].clone())),
        "clickup" => {
            let workspace = finished(clickup::workspace_of(src, key, at))?;
            (!workspace.is_empty()).then(|| ("workspace", Value::String(workspace)))
        }
        _ => None,
    };
    for mut view in all {
        if place.as_ref().is_some_and(|(field, id)| view[field] != *id) {
            continue;
        }
        view["everyone"] = Value::Bool(true);
        view["showDone"] = Value::Bool(true);
        let mut cursor = String::new();
        for _ in 0..PAGES {
            let page = finished(provider_page(src, &view, Some(&cursor)))?;
            let mut rows = page["tickets"].as_array().into_iter().flatten();
            if rows.any(|t| {
                t["key"]
                    .as_str()
                    .is_some_and(|k| k.eq_ignore_ascii_case(key))
            }) {
                return Ok(true);
            }
            match page["next"].as_str() {
                Some(next) if !next.is_empty() => cursor = next.to_owned(),
                _ => break,
            }
        }
    }
    Ok(false)
}
