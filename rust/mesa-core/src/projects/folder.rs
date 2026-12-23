//! Which project folder a working folder is in (projects/project-folder.ts `projectFolder`), and
//! a folder as a project candidate (projects/discover.ts `projectCandidate`).

use std::path::Path;

use serde_json::{Value, json};

/// Whether `path` holds mesa.yaml or `.git`: a candidate's test.
fn holds_project(path: &str) -> bool {
    Path::new(path).join("mesa.yaml").exists() || Path::new(path).join(".git").exists()
}

/// `projectCandidate`: `{path, name, configured, error?}` for a folder holding mesa.yaml or
/// `.git`, named by its mesa.yaml (`Invalid mesa.yaml` when it does not read), else its folder;
/// `None` for a folder that is none.
pub fn candidate(path: &str) -> Option<Value> {
    let configured = Path::new(path).join("mesa.yaml").exists();
    if !configured && !Path::new(path).join(".git").exists() {
        return None;
    }
    let mut name = crate::shared::text::slug::slugify(basename(path));
    let mut error = None;
    if configured {
        match crate::projects::registry::project_full(path) {
            Ok(project) => name = project["name"].as_str().unwrap_or_default().to_owned(),
            _ => error = Some("Invalid mesa.yaml"),
        }
    }
    let mut row = json!({"path": path, "name": name, "configured": configured});
    if let Some(error) = error {
        row["error"] = json!(error);
    }
    Some(row)
}

/// path.basename: the last part, trailing slashes aside.
fn basename(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path)
}

/// path.dirname for an absolute path.
fn dirname(path: &str) -> String {
    let path = path.trim_end_matches('/');
    match path.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(at) => path[..at].to_owned(),
    }
}

/// `projectFolder`: the nearest folder at or above `cwd`, below `home`, holding mesa.yaml or
/// `.git`, a linked worktree's being its main checkout's; none when `cwd` is no folder.
pub fn folder(home: &str, cwd: &str) -> Option<String> {
    if !Path::new(cwd).is_dir() {
        return None;
    }
    let below = format!("{home}/");
    let mut dir = cwd.to_owned();
    while dir.starts_with(&below) {
        if holds_project(&dir) {
            return Some(main_checkout(&dir).unwrap_or(dir));
        }
        dir = dirname(&dir);
    }
    None
}

/// A linked worktree's main checkout: its `.git` file points into `<main>/.git/worktrees/`.
fn main_checkout(dir: &str) -> Option<String> {
    let git = Path::new(dir).join(".git");
    if !std::fs::metadata(&git).ok()?.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(&git).ok()?;
    // /^gitdir:\s*(.+?)\s*$/m: the first line that holds one.
    let gitdir = text.split('\n').find_map(|line| {
        let rest = line.strip_prefix("gitdir:")?;
        let value = crate::shared::formats::schema::js_trim(rest);
        (!value.is_empty()).then_some(value)
    })?;
    let joined = if gitdir.starts_with('/') {
        gitdir.to_owned()
    } else {
        format!("{dir}/{gitdir}")
    };
    let resolved = normalize(&joined);
    let (main, last) = resolved.rsplit_once('/')?;
    let main = main.strip_suffix("/.git/worktrees")?;
    (!last.is_empty() && !main.is_empty() && Path::new(main).exists()).then(|| main.to_owned())
}

/// path.resolve's normalising of an absolute path.
pub(crate) fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_split_as_node_does() {
        assert_eq!(dirname("/a/b/"), "/a");
        assert_eq!(dirname("/a"), "/");
        assert_eq!(basename("/a/My App/"), "My App");
        assert_eq!(normalize("/a/b/../c/./d"), "/a/c/d");
    }
}
