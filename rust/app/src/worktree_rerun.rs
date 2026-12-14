//! `mesa worktrees rerun` (worktrees/service.ts `rerun`): the configured setup run again in one
//! of a project's linked worktrees (worktree_create.rs runs it).

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::{Failure, fail, say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (project, selected) = (call.one("project")?, call.one("checkout")?);
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let path = match crate::git::resolve_checkout(&registry, project, Some(selected)) {
        Ok(path) => path,
        Err(failed) => return Some(fail(json, failed.code, &failed.message)),
    };
    let entry = registry.iter().find(|e| e["name"] == project)?;
    let root = std::fs::canonicalize(entry["path"].as_str()?).ok()?;
    if Path::new(&path) == root {
        return Some(usage_error(
            json,
            "worktree setup can only rerun in a linked worktree",
        ));
    }
    // readProjectFile of a project whose mesa.yaml is gone restores it: the original's.
    let dir = entry["path"].as_str()?;
    if !Path::new(dir).join("mesa.yaml").exists() {
        return None;
    }
    let own = match crate::projects::project_full(dir)? {
        Ok(own) => own,
        Err(failure) => return Some(failure.answer(json)),
    };
    let setup = match crate::worktree_create::setup_argv(&config, &own, entry) {
        Ok(setup) => setup,
        Err(failure) => return Some(failure.answer(json)),
    };
    if setup.is_empty() {
        let failure = Failure::new("usage", "no worktree setup command is configured");
        return Some(failure.answer(json));
    }
    if let Err(message) = crate::worktree_create::run_setup(&path, &setup)? {
        return Some(usage_error(json, &message));
    }
    let data = json!({"path": path, "ran": true, "receipt": null});
    Some(say_data(json, &data, &format!("setup completed in {path}")))
}
