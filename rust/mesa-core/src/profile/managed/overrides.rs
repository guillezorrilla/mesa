//! The Project overrides (ADR-0013) the Managed config stands above.

use serde_json::{Value, json};

use super::{Managed, at, for_reader, parent};
use crate::cli::output::Failure;

/// A key of `mesa.yaml` and the managed one that stands above it.
const OVER: [(&str, &str); 8] = [
    ("agent", "defaultAgent"),
    ("skills", "skills"),
    ("coordinatorAllows", "sessions.coordinatorAllows"),
    ("worktrees.base", "worktrees.base"),
    ("worktrees.fetch", "worktrees.fetch"),
    ("worktrees.cleanupAfterDays", "worktrees.cleanupAfterDays"),
    ("git.commitMessageRecipe", "git.commitMessageRecipe"),
    ("git.pullRequestRecipe", "git.pullRequestRecipe"),
];

/// The keys of `project`, a mesa.yaml as it is written, that `managed` stands above.
pub fn of(managed: &Managed, project: &Value) -> Vec<&'static str> {
    let over = OVER
        .iter()
        .filter(|(_, key)| managed.profile(key).is_some());
    let set = over.filter(|(own, _)| !at(project, own).is_null());
    set.map(|(own, _)| *own).collect()
}

/// Refuses to set `dotted` of a mesa.yaml when the company manages it, and any while the managed
/// config cannot be used.
pub fn may_set(dotted: &str) -> Result<(), Failure> {
    let managed = super::current()?;
    let over = OVER.iter().find(|(own, _)| *own == dotted);
    match over.zip(managed) {
        Some(((_, key), managed)) if managed.profile(key).is_some() => {
            Err(super::held(dotted, dotted))
        }
        _ => Ok(()),
    }
}

/// `project`, a mesa.yaml as Mesa reads it, without what the company manages, and strict when the
/// company says every project is. Its own `sharing` stays: it can only share less.
pub fn applied(mut project: Value) -> Result<Value, Failure> {
    let Some(managed) = for_reader()? else {
        return Ok(project);
    };
    for own in of(&managed, &project) {
        if let Some((section, key)) = parent(&mut project, own) {
            section.shift_remove(key);
        }
    }
    if managed.only("guardrail") == "strict" {
        project["guardrail"] = json!("strict");
    }
    Ok(project)
}
