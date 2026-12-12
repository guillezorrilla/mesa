//! `logs views export` (logs/cloud-service.ts `views.export`, logs/views.ts `exportViews`): the
//! profile's saved Cloud Logs views written to a YAML file. config.rs leaves saved views to the
//! original, so only none are written here; a folder not there is the original's too.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let given = call.one("file")?;
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if !config["logs"]["views"].as_array()?.is_empty() {
        return None;
    }
    let file = crate::opened::absolute(given)?;
    let path = Path::new(&file);
    if !path.parent()?.is_dir() || path.is_dir() {
        return None;
    }
    let text = crate::yaml_out::document(&json!({"views": []}), None)?;
    crate::state::write_atomic(path, text.as_bytes(), 0o666)?;
    let data = json!({"file": file, "views": 0});
    Some(say_data(
        call.json,
        &data,
        &format!("wrote 0 views to {file}"),
    ))
}
