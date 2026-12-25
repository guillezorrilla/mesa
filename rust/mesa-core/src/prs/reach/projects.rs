//! Every registered project with the provider its origin is on.

use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::fail;
use crate::prs::reach::provider::provider_of;

/// `projects`: the registered projects (or the one asked for), each with its provider if any.
/// Each project's name, its provider when its origin is on one, and whether its origin is elsewhere.
pub type Providers = Vec<(String, Option<(&'static str, String)>, bool)>;

pub fn projects(call: &Call, only: Option<&str>) -> Option<Result<Providers, ExitCode>> {
    Some(providers(call, only))
}

/// `projects`, or the error that ends it: the config's, the registry's or a mesa.yaml's.
pub(crate) fn providers(call: &Call, only: Option<&str>) -> Result<Providers, ExitCode> {
    let json = call.json;
    let config = crate::profile::config::loaded(call)?;
    let file = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(std::path::Path::new(&file))
        .map_err(|failure| failure.answer(json))?;
    // listProjects reads every project's mesa.yaml: one it refuses is its error.
    let registry = crate::projects::registry::rows_read(&registry, &config)
        .map_err(|failure| failure.answer(json))?;
    if let Some(only) = only
        && !registry.iter().any(|p| p["name"] == only)
    {
        let message = format!("no project named {only}");
        return Err(fail(json, "not_found", &message));
    }
    let mut rows = Vec::new();
    for entry in &registry {
        let name = entry["name"].as_str().unwrap_or_default();
        if only.is_some_and(|o| o != name) {
            continue;
        }
        let path = entry["path"].as_str().unwrap_or_default();
        // resolveRemote: a remote git does not give (failed, or not in time) is no provider.
        let remote =
            crate::git::command::git(path, &["remote", "get-url", "origin"]).and_then(Result::ok);
        let found = remote.as_deref().and_then(provider_of);
        let elsewhere = remote.is_some() && found.is_none();
        rows.push((name.to_owned(), found, elsewhere));
    }
    Ok(rows)
}
