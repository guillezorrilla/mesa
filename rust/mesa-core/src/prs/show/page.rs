//! The last page of a pull request, `<number>.page.json`: what its screen opens with while `prs show` reads
//! the next one. It is only ever shown: every act reads the pull request again first.

use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::prs::kept_file::kept_file;
use crate::shared::state::{read_json, written};

const ENDING: &str = "page.json";
/// How long a page nobody opened again stays.
const KEPT: Duration = Duration::from_secs(14 * 86_400);

/// Null when none is kept.
pub(super) fn read(call: &Call, project: &str, number: f64) -> Value {
    let kept = read_json(&kept_file(call, project, number, ENDING));
    kept.flatten().unwrap_or_default()
}

/// Keeps `page` while its pull request is open. One that cannot be written is only read again.
pub(super) fn keep(call: &Call, project: &str, number: f64, page: &Value) {
    let file = kept_file(call, project, number, ENDING);
    if page["state"] != "open" {
        let _ = std::fs::remove_file(&file);
        return;
    }
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
        let _ = written(&file, page.to_string().as_bytes(), 0o600);
        prune(folder);
    }
}

fn prune(folder: &Path) {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for file in files.filter(|f| f.file_name().to_string_lossy().ends_with(ENDING)) {
        let at = file.metadata().and_then(|m| m.modified());
        let age = at
            .ok()
            .and_then(|at| SystemTime::now().duration_since(at).ok());
        if age.is_some_and(|age| age > KEPT) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}
