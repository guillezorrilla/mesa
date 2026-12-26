//! What a bot's Home in mode `ask` or `read` reads without asking: the folders of its projects, less the files
//! that hold secrets. Claude Code gets them as extra folders it may not edit; Codex's read-only
//! sandbox reads every folder already.

use std::path::Path;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::run::headless::SECRET_FILES;

/// What the folders may add to the one shell line tmux takes (launch.rs `command_refusal`).
/// shortcut: a folder past it still asks; pass them in a settings file if someone has that many.
const MAX_BYTES: usize = 1_500;

/// The folders a new Home of `bot` gets: its project's checkout, or with none every registered
/// project's, but for those under `cwd`, which it reads as its own; `None` in another mode.
pub(crate) fn folders(
    call: &Call,
    bot: &Value,
    cwd: Option<&str>,
) -> Result<Option<Vec<String>>, Failure> {
    if !unasked(crate::bots::crew::workers::permission(bot)) {
        return Ok(None);
    }
    let file = crate::profile::context::path_of(call, "registry");
    let projects = crate::projects::registry::registry_read(Path::new(&file))?;
    let paths = projects
        .iter()
        .filter(|project| bot["project"].is_null() || project["name"] == bot["project"])
        .filter_map(|project| project["path"].as_str())
        .filter(|path| Path::new(path).is_dir());
    Ok(Some(fitting(paths, cwd)))
}

/// Whether a Home in `mode` gets the folders.
pub(crate) fn unasked(mode: &str) -> bool {
    ["ask", crate::agents::permission_modes::READ].contains(&mode)
}

fn fitting<'a>(paths: impl Iterator<Item = &'a str>, cwd: Option<&str>) -> Vec<String> {
    let mut left = MAX_BYTES;
    paths
        .filter(|path| !cwd.is_some_and(|cwd| Path::new(path).starts_with(cwd)))
        // A rule reads these as its own, so the folder could not be kept from edits.
        .filter(|path| !path.contains(['*', '?', '[', ']', '{', '}', '(', ')', ',', '!', '\\']))
        .filter(|path| {
            let bytes = 2 * path.len() + "'--add-dir=' ,Edit(//**)".len();
            let fits = bytes <= left;
            left -= if fits { bytes } else { 0 };
            fits
        })
        .map(str::to_owned)
        .collect()
}

/// The folders the Home `record` was started with, while it asks or only reads: none in one started in
/// another mode, which still reads no secrets.
pub(crate) fn of(record: &Map<String, Value>) -> Option<Vec<String>> {
    record.get("bot")?;
    let mode = record.get("permissionMode").and_then(Value::as_str);
    let folders = record.get("reads").and_then(Value::as_array);
    let folders = folders.into_iter().flatten().filter_map(Value::as_str);
    mode.is_some_and(unasked)
        .then(|| folders.map(str::to_owned).collect())
}

/// Claude Code's deny rules of a Home that reads `folders`: no secrets anywhere, and no edit in the
/// folders, even once its running agent is given a mode that edits unasked.
pub(crate) fn denied(folders: &[String]) -> Vec<String> {
    let secrets = SECRET_FILES.iter().map(|file| format!("Read(//**/{file})"));
    let edits = folders.iter().map(|folder| format!("Edit(/{folder}/**)"));
    secrets.chain(edits).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn leaves_out_what_its_own_folder_has_and_what_a_rule_cannot_name() {
        let paths = ["/home/tide/cove", "/home/tidemark", "/srv/a,b", "/srv/reef"];
        let got = fitting(paths.into_iter(), Some("/home/tide"));
        assert_eq!(got, ["/home/tidemark", "/srv/reef"]);
        let many: Vec<String> = (0..99).map(|n| format!("/srv/project-{n}")).collect();
        let got = fitting(many.iter().map(String::as_str), None);
        assert!(got.len() > 10 && got.len() < 99, "{}", got.len());
    }

    #[test]
    fn only_a_home_that_asks_has_any() {
        let mut home = json!({"bot": "scout", "permissionMode": "ask", "reads": ["/srv/reef"]});
        assert_eq!(of(home.as_object().unwrap()).unwrap(), ["/srv/reef"]);
        let switched = json!({"bot": "scout", "permissionMode": "ask"});
        assert!(of(switched.as_object().unwrap()).unwrap().is_empty());
        let worker = json!({"permissionMode": "ask"});
        assert!(of(worker.as_object().unwrap()).is_none());
        home["permissionMode"] = json!("edits");
        assert!(of(home.as_object().unwrap()).is_none());
    }
}
