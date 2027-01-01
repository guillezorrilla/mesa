//! A bot kept to its projects changes only their tickets: those of a project's own repository, those it
//! imported, and those its followed views list.

use std::path::Path;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sources::fetch::Sources;
use crate::tickets::service::{finished, item_id, provider_page};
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
    let Some(bot) = crate::bots::projects::kept_caller(call)? else {
        return Ok(());
    };
    let projects = crate::bots::projects::of(&bot);
    if is_known(call, provider, key, &projects)?
        || is_listed(call, src, provider, key, at, &projects)?
    {
        return Ok(());
    }
    let what =
        format!("change {key}, which is of none of them: no ticket view they follow lists it");
    Err(crate::bots::projects::outside(&bot, &what))
}

/// Whether one of `projects` has the ticket with no tracker to ask: in its own GitHub repository, or
/// imported.
fn is_known(call: &Call, provider: &str, key: &str, projects: &[&str]) -> Result<bool, Failure> {
    let config = crate::profile::config::opened(call)?;
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&registry))?;
    let item = item_id(provider, key);
    Ok(projects.iter().any(|project| {
        let entry = registry.iter().find(|e| e["name"] == *project);
        let own = || {
            let path = entry.and_then(|e| e["path"].as_str());
            crate::automations::triggers::forges::forge_of(path).is_some_and(|(forge, repo)| {
                let of = key.split('#').next().unwrap_or_default();
                forge == "github" && of.eq_ignore_ascii_case(&repo)
            })
        };
        let imported = || {
            let vault = config["vault"].as_str().unwrap_or_default();
            let rows = crate::sources::imports::snapshots::rows(vault, project);
            rows.into_iter().flatten().any(|row| {
                let text = |key: &str| row[key].as_str().unwrap_or_default();
                format!("{}:{}", text("source"), text("id")).eq_ignore_ascii_case(&item)
            })
        };
        provider == "github" && own() || imported()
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
