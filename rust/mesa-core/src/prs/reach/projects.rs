//! Every registered project with the provider its origin is on.

use std::process::ExitCode;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::fail;
use crate::prs::reach::provider::provider_of;
use crate::shared::at_once::at_most;

/// How many projects are asked side by side.
pub(in crate::prs) const AT_ONCE: usize = 8;

/// Each project's name, its provider when its origin is on one, and whether its origin is elsewhere.
pub type Providers = Vec<(String, Option<(&'static str, String)>, bool)>;

/// The projects of `registry`, or the one asked for, or the error when it has none of that name.
pub(in crate::prs) fn asked_for<'a>(
    call: &Call,
    registry: &'a [Value],
    only: Option<&str>,
) -> Result<Vec<&'a Value>, ExitCode> {
    let some = registry
        .iter()
        .filter(|entry| only.is_none_or(|o| entry["name"] == o));
    let some: Vec<&Value> = some.collect();
    match only {
        Some(only) if some.is_empty() => {
            let message = format!("no project named {only}");
            Err(fail(call.json, "not_found", &message))
        }
        _ => Ok(some),
    }
}

/// The registered projects (or the one asked for), each with its provider if any, or the error that ends it: the config's, the registry's or a mesa.yaml's.
pub(crate) fn providers(call: &Call, only: Option<&str>) -> Result<Providers, ExitCode> {
    let json = call.json;
    let config = crate::profile::config::loaded(call)?;
    let file = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(std::path::Path::new(&file))
        .map_err(|failure| failure.answer(json))?;
    // listProjects reads every project's mesa.yaml: one it refuses is its error.
    let registry = crate::projects::registry::rows_read(&registry, &config)
        .map_err(|failure| failure.answer(json))?;
    let asked = asked_for(call, &registry, only)?;
    Ok(at_most(AT_ONCE, asked.into_iter(), |entry| {
        let name = entry["name"].as_str().unwrap_or_default();
        let path = entry["path"].as_str().unwrap_or_default();
        // resolveRemote: a remote git does not give (failed, or not in time) is no provider.
        let remote =
            crate::git::command::git(path, &["remote", "get-url", "origin"]).and_then(Result::ok);
        let found = remote.as_deref().and_then(provider_of);
        let elsewhere = remote.is_some() && found.is_none();
        (name.to_owned(), found, elsewhere)
    }))
}
