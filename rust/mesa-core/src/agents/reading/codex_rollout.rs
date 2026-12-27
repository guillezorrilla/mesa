//! A Codex thread's rollout read for its turns: whether the latest goes on, and who answers what it
//! asks. Codex writes each turn's start and end there, an error's too, which fires no hook.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::sessions::native::history::parsed;
use crate::shared::file_ends::last_matching_line;

/// How far back from the rollout's end its latest turn is looked for: each look reads it.
const TURN_TAIL: u64 = 1 << 20;

/// The latest turn a rollout names.
pub struct Turn {
    pub id: String,
    /// Started and not yet complete or aborted.
    pub going: bool,
    /// When it started, or ended.
    pub at: String,
}

/// The rollout a hook event's payload names, its home as the event log shortens it; found by its
/// thread when the log cut a long path.
pub fn file(payload: &Value) -> Option<PathBuf> {
    let path = payload["transcript_path"].as_str()?;
    let named = match path.strip_prefix("~/") {
        Some(rest) => Path::new(&crate::profile::context::home()).join(rest),
        None => PathBuf::from(path),
    };
    if named.exists() {
        return Some(named);
    }
    crate::usage::readers::transcript("codex", payload["session_id"].as_str()?)?
}

/// What `read` makes of the latest line it reads, of those holding one of `words`.
fn latest<T>(
    file: &Path,
    limit: Option<u64>,
    words: &[&str],
    read: impl Fn(&Map<String, Value>) -> Option<T>,
) -> Option<T> {
    last_matching_line(file, limit, |line| {
        if !words.iter().any(|w| line.contains(w)) {
            return Some(None);
        }
        Some(parsed(line)?.as_ref().and_then(&read))
    })
    .ok()??
}

/// The latest turn near the end of rollout `file`; none when it names none there.
pub fn turn(file: &Path) -> Option<Turn> {
    let words = ["\"task_started\"", "\"task_complete\"", "\"turn_aborted\""];
    latest(file, Some(TURN_TAIL), &words, |entry| {
        let payload = entry.get("payload")?;
        let going = match payload["type"].as_str()? {
            "task_started" => true,
            "task_complete" | "turn_aborted" => false,
            _ => return None,
        };
        Some(Turn {
            id: payload["turn_id"].as_str()?.to_owned(),
            going,
            at: entry.get("timestamp")?.as_str()?.to_owned(),
        })
    })
}

/// The terminal's last turn in this process, including changes made in its own pickers.
pub(crate) fn settings(file: &Path, since: &str) -> Option<Value> {
    latest(file, None, &["\"turn_context\""], |entry| {
        if entry.get("type")? != "turn_context" || entry.get("timestamp")?.as_str()? < since {
            return None;
        }
        entry.get("payload").cloned()
    })
}

/// Whether Codex's own review, not a person, answers what the latest turn in `file` asks.
pub fn reviews_itself(file: &Path) -> bool {
    latest(file, None, &["\"turn_context\""], |entry| {
        (entry.get("type")? == "turn_context").then(|| {
            entry.get("payload")?["approvals_reviewer"]
                .as_str()
                .map(str::to_owned)
        })?
    })
    .is_some_and(|reviewer| reviewer == crate::agents::permission_modes::AUTO_REVIEW)
}
