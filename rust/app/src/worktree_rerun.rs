//! `mesa worktrees rerun` (worktrees/service.ts `rerun`): the configured setup run again in a
//! linked worktree of the project (worktree_create.rs `script`, `run_script`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (project, selected) = (call.one("project")?, call.one("checkout")?);
    let config = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let registry =
        crate::projects::registry(Path::new(&crate::profile::path_of(call, "registry")))?;
    // The CLI hands the folder on as typed: realpath reads it from the working folder.
    let path = match crate::git::resolve_checkout(&registry, project, Some(selected)) {
        Ok(path) => path,
        Err(failed) => return Some(failed.print(json)),
    };
    let entry = registry.iter().find(|e| e["name"] == project)?;
    let repo = entry["path"].as_str()?;
    if std::fs::canonicalize(repo).ok()? == Path::new(&path) {
        let message = "worktree setup can only rerun in a linked worktree";
        return Some(usage_error(json, message));
    }
    // worktreeScript reads the project's mesa.yaml.
    let own = match crate::projects::project_full(repo)? {
        Ok(own) => own,
        Err(failure) => return Some(failure.answer(json)),
    };
    let setup = match crate::worktree_create::script(&config, &own, entry, "setup") {
        Ok(setup) => setup,
        Err(failure) => return Some(failure.answer(json)),
    };
    if let Err(message) = crate::worktree_create::run_script(&path, &setup, "setup")? {
        return Some(usage_error(json, &message));
    }
    let data = json!({"path": path, "ran": true, "receipt": null});
    Some(say_data(json, &data, &format!("setup completed in {path}")))
}
