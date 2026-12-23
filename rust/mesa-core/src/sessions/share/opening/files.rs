//! The files of a share that a session here reads: shown to the person, told to its agent, kept by the
//! sessions that go on from it, and removed with the last of them.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// What the agent is told of the share as its session starts, beside the share's own files.
pub(super) const TOLD: &str = "told.txt";
/// The record's field with the id of the session whose folder holds the share's files: its own, or
/// that of the session it was forked, resumed or handed off from.
pub(super) const FILES: &str = "shareFiles";
/// The shared conversation as the app shows it beside the session's own.
pub(super) const SHOWN: &str = "share.json";

/// The profile's folder of them, one for each session that started from a share.
pub(super) fn folder(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("shared")
}

/// What a session started from the one of `record` (a fork, a resume, a handoff) keeps of its share.
pub(crate) fn carried(record: &Map<String, Value>) -> Map<String, Value> {
    let keys = ["fromShare", FILES].into_iter();
    keys.filter_map(|key| Some((key.to_owned(), record.get(key)?.clone())))
        .collect()
}

/// The folder of the share's files that the session of `record` reads, when it has one.
fn files_of(call: &Call, record: &Map<String, Value>) -> Option<PathBuf> {
    let id = record.get(FILES)?.as_str()?;
    crate::profile::context::is_session_id(id).then(|| folder(call).join(id))
}

/// `mesa share show`: the shared conversation that a session here goes on from.
pub(in crate::sessions::share) fn show(call: &Call) -> Result<ExitCode, ExitCode> {
    let id = call.arg("session");
    let refuse = |failure: Failure| failure.answer(call.json);
    let sessions = crate::profile::context::path_of(call, "sessions");
    let record =
        crate::sessions::record::store::record(Path::new(&sessions), id).map_err(refuse)?;
    let Some(at) = files_of(call, &record) else {
        let message = format!("session {id} did not start from a share");
        return Err(refuse(Failure::usage(message)));
    };
    let read = |file: &str| {
        std::fs::read_to_string(at.join(file)).map_err(|e| {
            let file = at.join(file).display().to_string();
            let why = crate::shared::state::node_error(&e, "open", &file);
            refuse(Failure::new("not_found", why))
        })
    };
    let shown: Value = serde_json::from_str(&read(SHOWN)?)
        .map_err(|_| refuse(Failure::internal("the shared conversation does not read")))?;
    let text = if call.json {
        String::new()
    } else {
        read("share.md")?
    };
    Ok(say_data(call.json, &shown, text.trim_end()))
}

/// What the agent of `record` is told as it starts, when its session came from a share.
pub(crate) fn told(call: &Call, record: &Map<String, Value>) -> Option<String> {
    let told = std::fs::read_to_string(files_of(call, record)?.join(TOLD)).ok()?;
    let codex = record.get("agent").is_some_and(|agent| agent == "codex");
    let note = crate::agents::permission_modes::CODEX_SANDBOX_NOTE;
    Some(match codex {
        true => format!("{told}\n{note}"),
        false => told,
    })
}

/// The share's files that the session of `record` read, removed with the last session that has them.
pub(crate) fn forget(call: &Call, sessions: &Path, record: &Map<String, Value>) {
    let Some(at) = files_of(call, record) else {
        return;
    };
    // Records that do not read may have them too: then they stay.
    let others = crate::sessions::record::store::readable(sessions);
    let kept = others.is_none_or(|others| {
        let mut others = others.iter().filter(|r| r.get("id") != record.get("id"));
        others.any(|r| r.get(FILES) == record.get(FILES))
    });
    if !kept {
        let _ = std::fs::remove_dir_all(at);
    }
}
