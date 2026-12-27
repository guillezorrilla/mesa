//! `mesa worker <project> --task <id> --reuse`: a retried task started in the worktree and branch its
//! last worker left (its `attempts`, tasks/file.rs), so that attempt's commits and edits are kept.
//! Refused, starting nothing, when that worktree is gone or a live session holds it
//! (worktrees/create/mod.rs `checkout`).

use std::path::Path;

use serde_json::Value;

use crate::cli::dispatch::Call;

/// The last worker's worktree as a start takes it, and the paragraph its goal starts with; or why
/// it cannot be reused.
pub fn last_worktree(
    call: &Call,
    file: &Path,
    id: &str,
    project: &str,
) -> Option<Result<(Value, String), String>> {
    let (tasks, _) = crate::tasks::commands::peek(file).ok()?;
    let task = tasks.iter().find(|t| t["id"] == id)?;
    let Some(attempt) = task["attempts"].as_array().and_then(|a| a.last()) else {
        return Some(Err(format!(
            "task {id} has no earlier worker to reuse; drop --reuse"
        )));
    };
    let worker = attempt["worker"].as_str().unwrap_or_default();
    let dir = crate::profile::context::path_of(call, "sessions");
    let record = crate::sessions::record::store::get(Path::new(&dir), worker);
    let Some(path) = record
        .as_ref()
        .and_then(|r| r.get("worktree")?["path"].as_str())
    else {
        return Some(Err(format!(
            "worker {worker} left no worktree; drop --reuse to start fresh"
        )));
    };
    if !Path::new(path).is_dir() {
        return Some(Err(format!(
            "worker {worker}'s worktree {path} is gone; drop --reuse to start fresh"
        )));
    }
    let worktree = match crate::worktrees::create::checkout(call, project, path)? {
        Ok(worktree) => worktree,
        Err((_, message)) => return Some(Err(message)),
    };
    let reports = crate::profile::context::path_of(call, "reports");
    let report = if crate::sessions::record::privacy::protected(Path::new(&dir), worker) {
        Value::Null
    } else {
        match crate::reports::ledger::read(Path::new(&reports)) {
            Some(Ok(Some(ledger))) => ledger["explicit"][worker].clone(),
            _ => Value::Null,
        }
    };
    Some(Ok((worktree, paragraph(worker, attempt, &report))))
}

/// What the new worker reads first: how the last attempt ended, and whose uncommitted changes
/// these are.
fn paragraph(worker: &str, attempt: &Value, report: &Value) -> String {
    let ended = match report["message"]
        .as_str()
        .filter(|_| report["kind"] == "failed" || report["kind"] == "done")
    {
        Some(message) => format!(
            "reported {}: {message}",
            report["kind"].as_str().unwrap_or_default()
        ),
        None => match attempt["reason"].as_str() {
            Some(reason) => format!(
                "ended {}: {reason}",
                attempt["state"].as_str().unwrap_or_default()
            ),
            None => format!("ended {}", attempt["state"].as_str().unwrap_or_default()),
        },
    };
    format!(
        "[mesa] This task was tried before in this worktree. Worker {worker} {ended}. Uncommitted changes here are that attempt's; keep what helps."
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn the_goal_starts_with_how_the_last_attempt_ended() {
        let attempt =
            json!({"worker": "a1b2c3d4", "state": "failed", "reason": "ended without a report"});
        let report = json!({"kind": "failed", "message": "the tide fixture is missing"});
        let said = super::paragraph("a1b2c3d4", &attempt, &report);
        assert!(said.contains("Worker a1b2c3d4 reported failed: the tide fixture is missing."));
        assert!(said.contains("Uncommitted changes here are that attempt's"));
        let said = super::paragraph("a1b2c3d4", &attempt, &serde_json::Value::Null);
        assert!(said.contains("Worker a1b2c3d4 ended failed: ended without a report."));
    }
}
