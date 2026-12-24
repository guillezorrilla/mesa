//! Which file of a project looks like it holds keys, by its name or by what is in it, and whether git's
//! history holds the same.

use std::path::Path;

use crate::decisions::guardrail::patterns;
use crate::shared::process::run_bytes;

/// The largest file that is read for keys.
/// shortcut: a key in a larger one is not named, read it in parts if people keep keys in those.
pub(super) const READ: u64 = 16 << 20;
/// How long git gets for one answer.
const SECONDS: u64 = 120;

/// Whether the name of `rel` is one that files of keys have (sessions/run/headless.rs `SECRET_FILES`). An example or a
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
    crate::sessions::run::headless::SECRET_FILES
        .iter()
        .any(fits)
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
fn bytes(cwd: &str, args: &[&str]) -> Option<Vec<u8>> {
    let args = [&["-C", cwd, "-c", "core.fsmonitor=false"], args].concat();
    let (ok, said) = run_bytes("git", &args, SECONDS, None)??;
    ok.then_some(said)
}

/// `bytes` as text; what is no UTF-8 in it does not read.
pub(in crate::profile::moves::machine) fn git(cwd: &str, args: &[&str]) -> Option<String> {
    Some(String::from_utf8_lossy(&bytes(cwd, args)?).into_owned())
}

/// The files of which something that looks like keys is staged and not committed: it goes with the history.
/// One that git does not give is named too.
pub(in crate::profile::moves::machine) fn staged(cwd: &str) -> Vec<(String, String)> {
    // By its id, as a name may not read. Before the first commit all of it is only staged.
    let changed = git(
        cwd,
        &[
            "diff-index",
            "--cached",
            "--raw",
            "--no-abbrev",
            "-z",
            "HEAD",
        ],
    );
    let blobs: Vec<(String, String)> = match &changed {
        // `:<mode> <mode> <id> <id> <state>`, then the name.
        Some(all) => {
            let mut parts = all.split('\0');
            std::iter::from_fn(|| Some((parts.next()?, parts.next()?)))
                .filter_map(|(entry, name)| {
                    let mut words = entry.split(' ').skip(1);
                    blob(words.next()?, words.nth(1)?, name)
                })
                .collect()
        }
        // `<mode> <id> <stage>`, a tab and the name.
        None => {
            let all = git(cwd, &["ls-files", "--stage", "-z"]).unwrap_or_default();
            let all = all.split('\0').filter_map(|entry| {
                let (entry, name) = entry.split_once('\t')?;
                let mut words = entry.split(' ');
                blob(words.next()?, words.next()?, name)
            });
            all.collect()
        }
    };
    let why = |name: &str, id: &str| {
        let kind = match key_like(name) {
            true => "it looks like a file with keys".to_owned(),
            false => match bytes(cwd, &["cat-file", "blob", id]) {
                Some(text) => format!("{} is in it", patterns::secret_in(&text)?),
                None => "Mesa could not look for keys in it".to_owned(),
            },
        };
        Some(format!(
            "{kind}, and what is staged of it goes with the git history"
        ))
    };
    let named = blobs.into_iter();
    named
        .filter_map(|(name, id)| why(&name, &id).map(|why| (name, why)))
        .collect()
}

/// The name and id of what is staged; none for a submodule, and for a file that was removed or is in conflict.
fn blob(mode: &str, id: &str, name: &str) -> Option<(String, String)> {
    let is = mode != "160000" && id.bytes().any(|b| b != b'0');
    is.then(|| (name.to_owned(), id.to_owned()))
}

/// Whether `name` was committed as it is at `path`.
pub(in crate::profile::moves::machine) fn committed(cwd: &str, name: &str, path: &Path) -> bool {
    let kept = bytes(cwd, &["cat-file", "blob", &format!("HEAD:{name}")]);
    kept.is_some_and(|kept| std::fs::read(path).is_ok_and(|now| now == kept))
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
