//! `logs views export` (logs/cloud-service.ts `views.export`, logs/views.ts `exportViews`): the
//! profile's saved Cloud Logs views written to a YAML file. A folder not there is the
//! original's.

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
    let file = crate::opened::absolute(given)?;
    let path = Path::new(&file);
    if !path.parent()?.is_dir() || path.is_dir() {
        return None;
    }
    let views = config["logs"]["views"].as_array()?;
    let text = crate::yaml_out::document(&json!({"views": views}), None)?;
    crate::state::write_atomic(path, text.as_bytes(), 0o666)?;
    let data = json!({"file": file, "views": views.len()});
    let text = format!("wrote {} views to {file}", views.len());
    Some(say_data(call.json, &data, &text))
}
