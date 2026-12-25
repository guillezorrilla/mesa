//! The files Mesa keeps of one pull request, in the profile's `prs/<project>/`.

use std::path::{Path, PathBuf};

use crate::cli::dispatch::Call;
use crate::shared::formats::js_json::number_text;

/// `<number>.<ending>`: `json` has the verdicts, `findings.json` the findings, `reviewed.json` my finish,
/// `page.json` the page as it was last shown.
pub(super) fn kept_file(call: &Call, project: &str, number: f64, ending: &str) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "prs"))
        .join(project)
        .join(format!("{}.{ending}", number_text(number)))
}
