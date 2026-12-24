//! Which file of a project looks like it holds keys, by its name or by what is in it, and whether git's
//! history holds the same.

use std::collections::BTreeSet;
use std::path::Path;

use crate::decisions::guardrail::patterns;
use crate::git::command::git_within;

/// The largest file that is read for keys.
/// shortcut: a key in a larger one is not named, read it in parts if people keep keys in those.
pub(super) const READ: u64 = 16 << 20;
/// How long git gets for one answer.
const SECONDS: u64 = 120;

/// Whether the name of `rel` is one that files of keys have (skill.rs `SECRET_FILES`). An example or a
/// program's source is none.
pub(in crate::profile::moves::machine) fn key_like(rel: &str) -> bool {
    const PLAIN: [&str; 20] = [
        ".example",
        ".sample",
        ".template",
        ".dist",
        ".rs",
        ".ts",
        ".tsx",
        ".js",
        ".jsx",
        ".py",
        ".go",
        ".java",
        ".kt",
        ".swift",
        ".rb",
        ".php",
        ".cs",
        ".md",
        ".html",
        ".css",
    ];
    let rel = rel.to_lowercase();
    let name = rel.rsplit('/').next().unwrap_or_default();
    if PLAIN.iter().any(|end| name.ends_with(end)) {
        return false;
    }
    let fits = |pattern: &&str| match pattern.strip_suffix("/**") {
        Some(folder) => {
            rel.starts_with(&format!("{folder}/")) || rel.contains(&format!("/{folder}/"))
        }
        None => match (pattern.strip_prefix('*'), pattern.strip_suffix('*')) {
            (Some(end), Some(_)) => name.contains(end.trim_end_matches('*')),
            (Some(end), _) => name.ends_with(end),
            (_, Some(start)) => name.starts_with(start),
            _ => name == *pattern,
        },
    };
    crate::sessions::run::skill::SECRET_FILES.iter().any(fits)
}

/// Why the file at `path`, `rel` in its project, looks like it holds keys.
pub(in crate::profile::moves::machine) fn found(path: &Path, rel: &str) -> Option<String> {
    if key_like(rel) {
        return Some("it looks like a file with keys".to_owned());
    }
    if std::fs::metadata(path).ok()?.len() > READ {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(format!("{} is in it", patterns::secret_in(&bytes)?))
}

/// Git's answer about the repository at `cwd`, without the program its settings may name to watch files:
/// one that was unpacked there could name any.
pub(in crate::profile::moves::machine) fn git(cwd: &str, args: &[&str]) -> Option<String> {
    let args = [&["-c", "core.fsmonitor=false"], args].concat();
    git_within(cwd, &args, SECONDS).and_then(Result::ok)
}

/// The files of which something that looks like keys is staged and not committed: it goes with the history.
pub(in crate::profile::moves::machine) fn staged(
    cwd: &str,
    tracked: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let args = ["diff-index", "--cached", "--name-only", "-z", "HEAD"];
    // Before the first commit all of it is only staged.
    let names: Vec<String> = match git(cwd, &args) {
        Some(all) => all.split('\0').map(str::to_owned).collect(),
        None => tracked.iter().cloned().collect(),
    };
    let why = |name: &String| {
        let text = git(cwd, &["cat-file", "blob", &format!(":0:{name}")])?;
        let kind = match key_like(name) {
            true => "it looks like a file with keys".to_owned(),
            false => format!("{} is in it", patterns::secret_in(text.as_bytes())?),
        };
        Some(format!(
            "{kind}, and what is staged of it goes with the git history"
        ))
    };
    let all = names.iter().filter(|name| !name.is_empty());
    all.filter_map(|name| Some((name.clone(), why(name)?)))
        .collect()
}

/// Whether `name` was committed as it is at `path`.
pub(in crate::profile::moves::machine) fn committed(cwd: &str, name: &str, path: &Path) -> bool {
    let kept = git(cwd, &["cat-file", "blob", &format!("HEAD:{name}")]);
    kept.is_some_and(|kept| std::fs::read(path).is_ok_and(|now| now == kept.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_with_keys_is_known_by_its_name() {
        for name in [
            ".env",
            "a/.env.local",
            "server.PEM",
            "id_rsa",
            "secrets/a.txt",
            "x/aws-credentials",
            ".npmrc",
        ] {
            assert!(key_like(name), "{name}");
        }
        for name in [
            ".env.example",
            "src/credentials.ts",
            "environment",
            "keys.txt",
            "secrets.md",
        ] {
            assert!(!key_like(name), "{name}");
        }
    }
}
