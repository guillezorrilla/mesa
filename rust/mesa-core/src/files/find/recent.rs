//! The files opened last in each project, newest first: what breaks a tie in Quick Open.

use std::path::Path;

use serde_json::{Value, json};

/// How many a project keeps.
const KEPT: usize = 50;

/// `path` was opened in `project`. Not written down, only the order of a tie is lost.
pub fn opened(file: &Path, project: &str, path: &str) {
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    crate::shared::state::change_object(file, |all| {
        let mut paths = paths_of(all.get(project));
        paths.retain(|each| each != path);
        paths.insert(0, path.to_owned());
        paths.truncate(KEPT);
        all.insert(project.to_owned(), json!(paths));
        Some(())
    });
}

pub fn of(file: &Path, project: &str) -> Vec<String> {
    paths_of(crate::shared::state::read_object(file).get(project))
}

fn paths_of(kept: Option<&Value>) -> Vec<String> {
    let paths = kept.and_then(Value::as_array).into_iter().flatten();
    paths.filter_map(Value::as_str).map(str::to_owned).collect()
}
