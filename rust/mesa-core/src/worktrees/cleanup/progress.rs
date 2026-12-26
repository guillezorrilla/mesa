//! Where a project's running worktree scan or removal is, one file per run under the profile's
//! worktree-progress/, written as it moves and removed when it ends: `mesa worktrees progress`,
//! which the app's Review worktrees reads while one runs.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

/// A run being told of; its file goes when this drops, however the run ended.
pub(crate) struct Progress(PathBuf);

fn file(call: &Call, project: &str, run: &str) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root"))
        .join("worktree-progress")
        .join(format!("{project}.{run}.json"))
}

impl Progress {
    /// `run` is `scan` or `remove`.
    pub(crate) fn start(call: &Call, project: &str, run: &str) -> Progress {
        Progress(file(call, project, run))
    }

    /// What the run has done so far. A step that cannot be written is only not shown.
    pub(crate) fn step(&self, mut at: Value) {
        at["pid"] = json!(std::process::id());
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = crate::shared::state::write_atomic(&self.0, at.to_string().as_bytes(), 0o600);
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A run's last step, none when no run is on or its process is gone.
fn read(file: &Path) -> Value {
    let mut at = Value::Object(crate::shared::state::read_object(file));
    if !at["pid"]
        .as_f64()
        .is_some_and(crate::shared::process::alive)
    {
        return Value::Null;
    }
    if let Some(at) = at.as_object_mut() {
        at.remove("pid");
    }
    at
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let project = call.arg("project");
    if let Err(code) = crate::projects::registry::open_project(call, project) {
        return Some(code);
    }
    let of = |run: &str| read(&file(call, project, run));
    let data = json!({"scan": of("scan"), "remove": of("remove")});
    let line = |run: &str| match &data[run] {
        Value::Null => format!("no {run} is running"),
        at => format!("{run}: {} of {}", at["done"], at["total"]),
    };
    let text = format!("{}\n{}", line("scan"), line("remove"));
    Some(say_data(call.json, &data, &text))
}
