//! Which session holds what only one session may (sessions/record/holders.ts): a worktree, its
//! own and each additional project's, and the checkouts unfinished sessions use.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Value, json};

/// `heldWorktrees`: its own worktree, then each additional project's, each with its project.
pub fn held(r: &Value) -> Vec<(String, Value)> {
    let own = r["worktree"].is_object().then(|| {
        (
            r["project"].as_str().unwrap_or_default().to_owned(),
            r["worktree"].clone(),
        )
    });
    let additional = r["additional"].as_array().into_iter().flatten().map(|a| {
        (
            a["project"].as_str().unwrap_or_default().to_owned(),
            a["worktree"].clone(),
        )
    });
    own.into_iter().chain(additional).collect()
}

/// `worktreeHolders`: each worktree path's holder among `records` (oldest first), the newest.
pub fn worktree_holders(records: &[Value]) -> HashMap<String, String> {
    let mut holders = HashMap::new();
    for r in records {
        for (_, worktree) in held(r) {
            if let (Some(path), Some(id)) = (worktree["path"].as_str(), r["id"].as_str()) {
                holders.insert(path.to_owned(), id.to_owned());
            }
        }
    }
    holders
}

/// `takenOver`: each worktree `r` holds that a newer session holds now.
pub fn taken_over(r: &Value, holders: &HashMap<String, String>) -> Vec<Value> {
    held(r)
        .into_iter()
        .filter_map(|(project, worktree)| {
            let path = worktree["path"].as_str()?;
            let holder = holders.get(path).filter(|h| r["id"] != h.as_str())?;
            Some(json!({"project": project, "worktree": path, "holder": holder}))
        })
        .collect()
}

/// `real`: `path` as the file system resolves it; when it is gone, its nearest folder that is
/// there resolved, with the rest as written.
pub fn real(path: &str) -> String {
    if let Some(found) = std::fs::canonicalize(path)
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
    {
        return found;
    }
    let p = Path::new(path);
    match (p.parent(), p.file_name().and_then(|n| n.to_str())) {
        (Some(parent), Some(name)) if parent != p => {
            Path::new(&real(parent.to_str().unwrap_or_default()))
                .join(name)
                .to_string_lossy()
                .into_owned()
        }
        _ => path.to_owned(),
    }
}

/// `checkoutHolders`: the unfinished sessions using checkout `path` of `project` (rooted at
/// `root`), including one in a folder below it.
pub fn checkout_holders<'a>(
    records: &'a [Value],
    project: &str,
    root: &str,
    path: &str,
) -> Vec<&'a Value> {
    records
        .iter()
        .filter(|r| {
            if crate::shared::formats::js_json::truthy(&r["endedAt"]) {
                return false;
            }
            let mut folders: Vec<String> = held(r)
                .into_iter()
                .filter(|(p, _)| p == project)
                .filter_map(|(_, w)| w["path"].as_str().map(str::to_owned))
                .collect();
            if r["project"] == project && !r["worktree"].is_object() {
                folders.push(r["cwd"].as_str().unwrap_or(root).to_owned());
            }
            folders
                .iter()
                .map(|f| real(f))
                .any(|cwd| cwd == path || cwd.starts_with(&format!("{path}/")))
        })
        .collect()
}
