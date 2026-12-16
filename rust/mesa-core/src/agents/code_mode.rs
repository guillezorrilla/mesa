//! Claude Code's Code Mode, where the agent works by writing scripts whose tool calls its transcript
//! keeps beside them: whether a conversation runs in it, and whether `claude -p` (Structured view,
//! ADR-0029) can continue one.

use std::path::Path;
use std::sync::LazyLock;

use serde_json::{Value, json};

use crate::release::semver;
use crate::sessions::native::history::last_matching_line;

/// The first Claude Code whose `claude -p --resume` takes a Code Mode conversation (its changelog).
pub const RESUMES: &str = "2.1.339";
/// Holds the last lines of a transcript, each of which names the version that wrote it.
const VERSION_TAIL: u64 = 256 << 10;

/// Whether the conversation in transcript `file` runs in Code Mode: its last `repl-mode` line,
/// which says `left` once it moved to the ordinary tools for good.
pub fn on(file: &Path) -> bool {
    let read = last_matching_line(file, None, |line| {
        if !line.contains("\"repl-mode\"") {
            return Some(None);
        }
        let parsed = serde_json::from_str::<Value>(line).ok();
        Some(
            parsed
                .filter(|v| v["type"] == "repl-mode")
                .map(|v| v["replMode"] == true && v["left"] != true),
        )
    });
    matches!(read, Ok(Some(Some(true))))
}

/// Whether only the terminal continues the conversation in transcript `file`: one in Code Mode,
/// with a Claude Code older than `RESUMES`. `installed` is asked only of a conversation an older one
/// wrote, and the whole transcript is read only when that one is still installed.
pub fn terminal_only(file: &Path, installed: &Installed) -> bool {
    let wrote = last_matching_line(file, Some(VERSION_TAIL), |line| {
        if !line.contains("\"version\"") {
            return Some(None);
        }
        let parsed = serde_json::from_str::<Value>(line).ok();
        Some(parsed.and_then(|v| v["version"].as_str().map(str::to_owned)))
    });
    let wrote = wrote.ok().flatten().flatten();
    !wrote.as_deref().is_some_and(resumes) && !**installed && on(file)
}

/// Whether the `claude` on PATH resumes Code Mode, asked once for all the conversations it is for.
pub type Installed = LazyLock<bool>;

pub fn installed() -> Installed {
    LazyLock::new(installed_resumes)
}

/// Whether the `claude` on PATH is new enough, as it may be under a session an older one started.
fn installed_resumes() -> bool {
    crate::shared::process::run("claude", &["--version"], 5)
        .filter(|ran| ran.ok)
        .and_then(|ran| crate::doctor::run::first_version(&ran.stdout).map(resumes))
        .unwrap_or(false)
}

fn resumes(version: &str) -> bool {
    let (Some(version), Some(first)) = (semver::parse(version), semver::parse(RESUMES)) else {
        return false;
    };
    semver::compare(&version, &first).is_ge()
}

/// The `env` of the `--settings` a `claude -p` needs to stay in Code Mode; without it the
/// conversation leaves Code Mode for good.
pub fn env() -> Value {
    json!({"CLAUDE_CODE_EXPERIMENTAL_CODE_MODE": "1"})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_mode_and_the_version() {
        let dir = std::env::temp_dir().join(format!("mesa-code-mode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.jsonl");
        let on_with = |text: &str| {
            std::fs::write(&file, text).unwrap();
            on(&file)
        };
        assert!(!on_with("{\"type\":\"user\"}\n"));
        assert!(!on_with(
            "{\"type\":\"repl-mode\",\"replMode\":true}\n{\"type\":\"repl-mode\",\"replMode\":true,\"left\":true}\n"
        ));
        assert!(on_with(
            "{\"type\":\"user\",\"version\":\"2.1.348\"}\n{\"type\":\"repl-mode\",\"replMode\":true}\n"
        ));
        assert!(!terminal_only(&file, &installed()));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(resumes("2.1.339") && resumes("2.2.0"));
        assert!(!resumes("2.1.337") && !resumes("unknown"));
    }
}
