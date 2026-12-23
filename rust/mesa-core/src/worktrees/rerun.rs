//! `mesa worktrees rerun` (worktrees/service.ts `rerun`): the configured setup run again in a
//! linked worktree of the project (worktrees/create/mod.rs `script`, `run_script`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(rerun(call).unwrap_or_else(|code| code))
}

/// `rerun`: the answer, or the error that ends it.
fn rerun(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let (project, selected) = (call.arg("project"), call.arg("checkout"));
    let config = crate::profile::config::loaded(call)?;
    let file = crate::profile::context::path_of(call, "registry");
    let registry =
        crate::projects::registry::registry_read(Path::new(&file)).map_err(|f| f.answer(json))?;
    // The CLI hands the folder on as typed: realpath reads it from the working folder.
    let path = crate::git::command::resolve_checkout(&registry, project, Some(selected))
        .map_err(|failed| failed.print(json))?;
    // INFALLIBLE: resolve_checkout found the project in this registry.
    let entry = registry
        .iter()
        .find(|e| e["name"] == project)
        .expect("a registered project");
    let repo = entry["path"].as_str().unwrap_or_default();
    if std::fs::canonicalize(repo).is_ok_and(|root| root == Path::new(&path)) {
        let message = "worktree setup can only rerun in a linked worktree";
        return Ok(usage_error(json, message));
    }
    // worktreeScript reads the project's mesa.yaml.
    let file = Path::new(repo).join("mesa.yaml");
    if !file.exists() {
        let message =
            format!("no mesa.yaml in {repo}; add one or run mesa register {repo} --create");
        return Ok(fail(json, "not_found", &message));
    }
    let own = crate::projects::registry::project_full(repo).map_err(|f| f.answer(json))?;
    let setup = crate::worktrees::create::script(&config, &own, entry, "setup")
        .map_err(|f| f.answer(json))?;
    let ran = crate::worktrees::create::run_script(&path, &setup, "setup")
        .unwrap_or_else(|| Err(format!("setup could not run in {path}")));
    if let Err(message) = ran {
        return Ok(usage_error(json, &message));
    }
    let data = json!({"path": path, "ran": true, "receipt": null});
    Ok(say_data(json, &data, &format!("setup completed in {path}")))
}
