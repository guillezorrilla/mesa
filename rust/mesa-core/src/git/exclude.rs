//! `excludeFromGit` (git/exclude.ts): Mesa's local paths (skill links, nested worktrees) added once
//! to the uncommitted exclude file of the repository a folder is in, shared by its worktrees.

use std::io::Write;
use std::path::Path;

use crate::sessions::record::opened::absolute;

const HEADER: &str = "# Mesa local paths";

/// `repositoryOf`: the repository's top (the folder holding `.git`, walking up) and its exclude
/// file; `Some(None)` outside one, `None` for a `.git` this does not read.
fn repository_of(folder: &str) -> Option<Option<(String, String)>> {
    let mut top = absolute(folder)?;
    loop {
        let dot_git = format!("{}/.git", top.trim_end_matches('/'));
        if let Ok(stat) = std::fs::metadata(&dot_git) {
            if stat.is_dir() {
                return Some(Some((top, format!("{dot_git}/info/exclude"))));
            }
            let text = String::from_utf8(std::fs::read(&dot_git).ok()?).ok()?;
            // /^gitdir: (.+)$/m: the first line that starts with it.
            let Some(gitdir) = text
                .split('\n')
                .find_map(|l| l.strip_prefix("gitdir: ").filter(|g| !g.is_empty()))
                .map(crate::shared::formats::schema::js_trim)
                .filter(|g| !g.is_empty())
            else {
                return Some(None);
            };
            let own = join(&top, gitdir)?;
            let common = format!("{own}/commondir");
            let root = if Path::new(&common).exists() {
                let text = String::from_utf8(std::fs::read(&common).ok()?).ok()?;
                join(&own, crate::shared::formats::schema::js_trim(&text))?
            } else {
                own
            };
            return Some(Some((top, format!("{root}/info/exclude"))));
        }
        if top == "/" {
            return Some(None);
        }
        top = absolute(&format!("{top}/.."))?;
    }
}

/// `path.resolve(base, rel)`.
fn join(base: &str, rel: &str) -> Option<String> {
    if rel.starts_with('/') {
        absolute(rel)
    } else {
        absolute(&format!("{base}/{rel}"))
    }
}

/// `excludeFromGit(folder, paths)`: `Some(())` when done (or nothing to do), `None` when it
/// could not be done as core does it.
pub fn exclude(folder: &str, paths: &[String]) -> Option<()> {
    let Some((top, file)) = repository_of(folder)? else {
        return Some(());
    };
    if paths.is_empty() {
        return Some(());
    }
    let have: Vec<String> = if Path::new(&file).exists() {
        String::from_utf8(std::fs::read(&file).ok()?)
            .ok()?
            .split('\n')
            .map(str::to_owned)
            .collect()
    } else {
        Vec::new()
    };
    let base = absolute(folder)?;
    let mut lines = Vec::new();
    for p in paths {
        let full = absolute(&format!("{base}/{p}"))?;
        // path.relative(top, full): `full` is under `top`, which walking up found.
        let rel = if top == "/" {
            full.strip_prefix('/')?
        } else {
            full.strip_prefix(&top)?.strip_prefix('/')?
        };
        let line = format!("/{rel}");
        if !have.contains(&line) {
            lines.push(line);
        }
    }
    if lines.is_empty() {
        return Some(());
    }
    std::fs::create_dir_all(Path::new(&file).parent()?).ok()?;
    let header = if have.iter().any(|l| l == HEADER) {
        String::new()
    } else {
        format!("{HEADER}\n")
    };
    let lead = if !have.is_empty() && have.last().is_some_and(|l| !l.is_empty()) {
        "\n"
    } else {
        ""
    };
    let text = format!("{lead}{header}{}\n", lines.join("\n"));
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .ok()?
        .write_all(text.as_bytes())
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_each_path_once_under_the_header() {
        let dir = std::env::temp_dir().join(format!(
            "mesa-exclude-{}",
            crate::shared::state::uuid().unwrap_or_default()
        ));
        let repo = dir.join("repo");
        std::fs::create_dir_all(repo.join(".git/info")).unwrap();
        std::fs::write(repo.join(".git/info/exclude"), "# git's own").unwrap();
        let repo = repo.to_str().unwrap();
        let paths = vec![".claude/skills/mesa".to_owned()];
        assert_eq!(exclude(repo, &paths), Some(()));
        assert_eq!(exclude(repo, &paths), Some(()));
        let text = std::fs::read_to_string(format!("{repo}/.git/info/exclude")).unwrap();
        assert_eq!(
            text,
            "# git's own\n# Mesa local paths\n/.claude/skills/mesa\n"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
