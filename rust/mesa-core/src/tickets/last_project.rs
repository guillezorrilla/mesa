//! `mesa tickets last-project`: the project a session on a ticket of a Tracker scope last started
//! in, kept in tickets.yaml by the scope's id, which the start chooser picks first.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};
use crate::tickets::scope_id::ScopeId;
use crate::tickets::views;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(last(call).unwrap_or_else(|code| code))
}

fn last(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let given = call.arg("scope");
    let scope = ScopeId::parse(given)
        .filter(ScopeId::is_top)
        .map(|_| given)
        .ok_or_else(|| {
            let message = format!(
                "{given} is not the id of a Jira project, GitHub repo, ClickUp Space or Linear team; see mesa tickets scopes"
            );
            usage_error(json, &message)
        })?;
    let project = match call.one("project").filter(|name| !name.is_empty()) {
        Some(name) => {
            let name = views::project(call, name)?;
            views::update(call, |tickets| {
                tickets["lastProjects"][scope] = json!(name);
                Ok(())
            })?;
            Some(name.to_owned())
        }
        None => {
            crate::profile::config::loaded(call)?;
            let tickets = views::loaded(call).map_err(|failure| failure.answer(json))?;
            let file = crate::profile::context::path_of(call, "registry");
            let registry = crate::projects::registry::registry_read(Path::new(&file))
                .map_err(|failure| failure.answer(json))?;
            // One unregistered since is no longer a project to start in.
            tickets["lastProjects"][scope]
                .as_str()
                .filter(|name| registry.iter().any(|entry| entry["name"] == *name))
                .map(str::to_owned)
        }
    };
    let text = match &project {
        Some(name) => format!("{scope} last started in {name}"),
        None => format!("No session has started on a ticket of {scope}"),
    };
    Ok(say_data(
        json,
        &json!({"scope": scope, "project": project}),
        &text,
    ))
}
