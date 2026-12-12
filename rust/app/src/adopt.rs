//! `mesa adopt` of a conversation that is nowhere: sessions/start/adopt.ts `adoptSession` up to its
//! not_found, when no session record of any profile names the id (it may hold it), no listing can
//! list it (Claude Code's runs `claude`, Codex's reads rollouts of the last 10 minutes), and no
//! transcript or rollout on disk is it. Anything else goes to the original.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use crate::dispatch::Call;
use crate::output::fail;

pub fn not_found(call: &Call, id: &str) -> Option<ExitCode> {
    // sessionName: a given name must hold more than whitespace.
    if call
        .values
        .value("name")
        .is_some_and(|n| crate::schema::js_trim(n).is_empty())
    {
        return Some(crate::output::usage_error(call.json, "the name is empty"));
    }
    // shortcut: CLAUDE_CONFIG_DIR and CODEX_HOME move the folders; the original reads them, add
    // them here if adopting under them gets common.
    let set = |key: &str| std::env::var_os(key).is_some_and(|v| !v.is_empty());
    if set("CLAUDE_CONFIG_DIR") || set("CODEX_HOME") || crate::which::on_path("claude") {
        return None;
    }
    let home = std::env::var("HOME").ok()?;
    // path.join normalises; a HOME it would change is the original's.
    if home.len() < 2 || home.ends_with('/') || home.contains("//") || home.contains("/.") {
        return None;
    }
    // agentSessionHolder, then the other profiles' records (elsewhere): any record naming it.
    let root = crate::profile::path(call, "root")?;
    if mentions(Path::new(&root).parent()?, id)? {
        return None;
    }
    let transcripts = format!("{home}/.claude/projects");
    if transcript(Path::new(&transcripts), id)? {
        return None;
    }
    let sessions = format!("{home}/.codex/sessions");
    if rollout(Path::new(&sessions), id)? {
        return None;
    }
    let message =
        format!("no Claude Code or Codex session {id}, live or in {transcripts}, {sessions}");
    Some(fail(call.json, "not_found", &message))
}

/// Whether a record file under any profile's `sessions/` holds `id` anywhere in its text.
fn mentions(profiles: &Path, id: &str) -> Option<bool> {
    let Ok(entries) = std::fs::read_dir(profiles) else {
        return Some(false);
    };
    for profile in entries.flatten() {
        let mut files = Vec::new();
        walk(&profile.path().join("sessions"), &mut files)?;
        for file in files {
            if std::fs::read(&file)
                .ok()?
                .windows(id.len())
                .any(|w| w == id.as_bytes())
            {
                return Some(true);
            }
        }
    }
    Some(false)
}

/// `transcriptFile`: `<folder>/<id>.jsonl` in some folder of Claude Code's transcripts.
fn transcript(transcripts: &Path, id: &str) -> Option<bool> {
    if !transcripts.exists() {
        return Some(false);
    }
    let name = format!("{id}.jsonl");
    Some(
        std::fs::read_dir(transcripts)
            .ok()?
            .flatten()
            .any(|f| f.path().join(&name).exists()),
    )
}

/// A rollout Codex names for `id` (threadForId), or one written in the last 10 minutes, whose
/// thread the listing reads from inside it.
fn rollout(sessions: &Path, id: &str) -> Option<bool> {
    let mut files = Vec::new();
    walk(sessions, &mut files)?;
    let recent = SystemTime::now().checked_sub(Duration::from_secs(11 * 60))?;
    let named = format!("-{id}.jsonl");
    Some(files.iter().any(|f| {
        let name = f.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let rollout = name.starts_with("rollout-") && name.ends_with(".jsonl");
        rollout
            && (name.ends_with(&named)
                || std::fs::metadata(f)
                    .and_then(|m| m.modified())
                    .map_or(true, |m| m >= recent))
    }))
}

/// Every file below `dir` (none when it is not there); `None` when a folder cannot be read.
fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> Option<()> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (!dir.exists()).then_some(());
    };
    for entry in entries {
        let entry = entry.ok()?;
        let kind = entry.file_type().ok()?;
        if kind.is_dir() {
            walk(&entry.path(), files)?;
        } else {
            files.push(entry.path());
        }
    }
    Some(())
}
