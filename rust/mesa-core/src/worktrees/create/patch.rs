//! Another person's patch applied to a new worktree (mesa open --apply-diff). It is untrusted: one that
//! would change what an agent, git or the editor obeys there is refused, whole.

use crate::shared::process::Ran;

/// Folders and files whose content runs, or instructs an agent, by being there. A mesa.yaml does
/// not: its scripts wait for the person's approval (projects/trust.rs).
const FOLDERS: [&str; 10] = [
    ".git",
    ".claude",
    ".codex",
    ".agents",
    ".gemini",
    ".cursor",
    ".husky",
    ".githooks",
    ".vscode",
    ".idea",
];
const FILES: [&str; 9] = [
    ".mcp.json",
    "agents.md",
    "agents.override.md",
    "claude.md",
    "claude.local.md",
    "gemini.md",
    ".envrc",
    ".gitmodules",
    ".cursorrules",
];

/// `git apply` in the checkout at `path`, the patch on its stdin; `Err` is git's reason.
fn git_apply(path: &str, patch: &str, flags: &[&str]) -> Result<String, String> {
    let args = [&["-C", path, "apply"], flags, &["-"]].concat();
    let input = Some(patch.as_bytes());
    let ran: Option<Ran> = crate::shared::process::run_input("git", &args, 60, input);
    let ran = ran.ok_or("git did not answer within 60 s")?;
    match ran.ok {
        true => Ok(ran.stdout),
        false => Err(ran.detail().unwrap_or_default().to_owned()),
    }
}

/// A path's part as macOS's file system compares it: any case, and letters that fold to another.
fn folded(part: &str) -> String {
    part.to_uppercase().to_lowercase()
}

/// The files `patch` changes as git reads it, each with its lines added and removed: another reader
/// of patches could miss one that git would apply. None when git reads no patch in it.
pub(crate) fn changed(patch: &str) -> Option<Vec<(String, u64, u64)>> {
    let numstat = git_apply("/", patch, &["--numstat", "-z"]).ok()?;
    let row = |row: &str| {
        let mut parts = row.splitn(3, '\t');
        let mut lines = || parts.next().map(|n| n.parse().unwrap_or(0));
        let (added, removed) = (lines()?, lines()?);
        Some((parts.next()?.to_owned(), added, removed))
    };
    Some(numstat.split('\0').filter_map(row).collect())
}

/// The paths a `--numstat -z` names.
fn paths(numstat: &str) -> impl Iterator<Item = &str> {
    numstat
        .split('\0')
        .filter_map(|row| row.splitn(3, '\t').nth(2))
}

/// Whether an agent, git or an editor obeys what is at `path`.
fn forbidden(path: &str) -> bool {
    path.split('/').any(|part| {
        let part = folded(part);
        FOLDERS.contains(&&*part) || FILES.contains(&&*part)
    })
}

/// Whether the patch gives a file any mode but a plain file's: a symbolic link or a submodule. Only
/// git's own two spellings pass, as git reads a mode loosely (`+120000`). A line of a file starts
/// with a space, + or -, so only git's own lines are read here.
fn odd_mode(patch: &str) -> bool {
    patch.split(['\n', '\r']).any(|line| {
        let mode = [
            "new file mode ",
            "new mode ",
            "old mode ",
            "deleted file mode ",
        ]
        .iter()
        .find_map(|start| line.strip_prefix(start))
        .or_else(|| line.strip_prefix("index ")?.split_once(' ').map(|(_, m)| m));
        mode.is_some_and(|mode| !["100644", "100755"].contains(&mode))
    })
}

/// Why `patch` may not go into the checkout at `path`, whether it fits there or not.
fn safe(path: &str, patch: &str) -> Result<(), String> {
    let link = || Err("it makes or changes a symbolic link or a submodule".to_owned());
    if odd_mode(patch) {
        return link();
    }
    let new = git_apply(path, patch, &["--numstat", "-z"])?;
    // Read backwards it names the old paths: a rename must not move a forbidden file away.
    let old = git_apply(path, patch, &["--numstat", "-z", "-R"])?;
    for changed in paths(&new).chain(paths(&old)) {
        if forbidden(changed) {
            let changed = crate::shared::text::untrusted::short(changed, 200).unwrap_or_default();
            return Err(format!(
                "it changes {changed}, which an agent, git or an editor obeys"
            ));
        }
        // A patch without a mode can point a link that is there already somewhere else.
        if std::path::Path::new(path).join(changed).is_symlink() {
            return link();
        }
    }
    Ok(())
}

/// Why `patch` cannot go into the checkout at `path`, when it cannot.
pub(crate) fn check(path: &str, patch: &str) -> Result<(), String> {
    safe(path, patch)?;
    git_apply(path, patch, &["--check"]).map(drop)
}

/// The files of `patch` that are different at `commit` of the repository at `path`, so that it does not
/// fit there; `Err` when it may not go in at all. Read in an index of its own: no checkout changes.
pub(crate) fn misfits(path: &str, commit: &str, patch: &str) -> Result<Vec<String>, String> {
    safe(path, patch)?;
    let name = crate::shared::state::uuid().ok_or("this Mac gave no random bytes")?;
    let index = std::env::temp_dir().join(format!("mesa-index-{name}"));
    let env = [("GIT_INDEX_FILE", index.to_str().unwrap_or_default())];
    let git = |args: &[&str], input: &str| -> Result<(), String> {
        let args = [&["-C", path], args].concat();
        let ran = crate::shared::process::run_input_env("git", &args, 60, input.as_bytes(), &env);
        let ran = ran.ok_or("git did not answer within 60 s")?;
        match ran.ok {
            true => Ok(()),
            false => Err(ran.detail().unwrap_or_default().to_owned()),
        }
    };
    let fits = |patch: &str| git(&["apply", "--cached", "--check", "-"], patch);
    let read = || {
        git(&["read-tree", commit], "")?;
        let Err(why) = fits(patch) else {
            return Ok(Vec::new());
        };
        let parts = crate::phone::answer::changes::patch_files(patch).into_iter();
        let parts = parts.map(|part| part.lines.join("\n") + "\n");
        let bad: Vec<String> = parts
            .filter(|part| fits(part).is_err())
            .flat_map(|part| changed(&part).unwrap_or_default())
            .map(|(path, _, _)| path)
            .collect();
        if bad.is_empty() { Err(why) } else { Ok(bad) }
    };
    let found = read();
    let _ = std::fs::remove_file(&index);
    found
}

/// `patch` applied, unstaged, to the checkout at `path`, checked again: its setup ran since.
pub(crate) fn apply(path: &str, patch: &str) -> Result<(), String> {
    check(path, patch)?;
    git_apply(path, patch, &["--whitespace=nowarn"]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_agent_or_git_obeys_is_never_changed() {
        for path in [
            "AGENTS.md",
            "docs/Claude.md",
            ".CLAUDE/settings.json",
            "a/.git/config",
            ".v\u{17f}code/tasks.json",
        ] {
            assert!(forbidden(path), "{path}");
        }
        assert!(!forbidden("src/agents.rs"));
    }

    #[test]
    fn only_a_plain_files_modes_pass() {
        for line in [
            "new file mode 120000",
            "new file mode +120000",
            "new mode 120000",
            "index 1..2 120000",
            "index 1..2 +120000",
            "new file mode 0160000",
            "new file mode  120000",
        ] {
            assert!(odd_mode(&format!("diff --git a/x b/x\n{line}\n")), "{line}");
        }
        for line in ["index 1..2 100644\n+new file mode 120000", "index 1..2"] {
            assert!(!odd_mode(&format!("{line}\n")), "{line}");
        }
    }

    #[test]
    fn a_patch_moves_no_forbidden_file_and_turns_no_link() {
        let root = std::env::temp_dir().join(format!("mesa-patch-{}", std::process::id()));
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        std::fs::write(root.join(".claude/settings.json"), "{}\n").unwrap();
        std::fs::write(root.join("cove.rs"), "tide\n").unwrap();
        std::os::unix::fs::symlink("cove.rs", root.join("lamp")).unwrap();
        let at = root.to_str().unwrap();
        let moved = "diff --git a/.claude/settings.json b/notes.txt\nsimilarity index 100%\nrename from .claude/settings.json\nrename to notes.txt\n";
        assert!(
            check(at, moved)
                .unwrap_err()
                .contains(".claude/settings.json")
        );
        let turned = "--- a/lamp\n+++ b/lamp\n@@ -1 +1 @@\n-cove.rs\n\\ No newline at end of file\n+/etc/hosts\n\\ No newline at end of file\n";
        assert!(check(at, turned).unwrap_err().contains("symbolic link"));
        let plain = "--- a/cove.rs\n+++ b/cove.rs\n@@ -1 +1,2 @@\n tide\n+lamp\n";
        assert_eq!(check(at, plain), Ok(()));
        // The files a person is shown are git's reading, with or without a `diff --git` line.
        assert_eq!(changed(plain), Some(vec![("cove.rs".to_owned(), 1, 0)]));
        // Against a commit, whatever the checkout has now.
        let git = |args: &[&str]| {
            let who = [
                "-C",
                at,
                "-c",
                "user.name=Ada",
                "-c",
                "user.email=ada@example.com",
            ];
            let ran = crate::shared::process::run("git", &[&who, args].concat(), 5);
            assert!(ran.unwrap().ok, "{args:?}");
        };
        git(&["init", "-q"]);
        git(&["add", "cove.rs"]);
        git(&["commit", "-qm", "Tide"]);
        std::fs::write(root.join("cove.rs"), "ebb\n").unwrap();
        let two = "diff --git a/cove.rs b/cove.rs\n--- a/cove.rs\n+++ b/cove.rs\n@@ -1 +1,2 @@\n tide\n+lamp\ndiff --git a/reef.rs b/reef.rs\n--- a/reef.rs\n+++ b/reef.rs\n@@ -1 +1 @@\n-old\n+new\n";
        assert_eq!(misfits(at, "HEAD", plain), Ok(vec![]));
        assert_eq!(misfits(at, "HEAD", two), Ok(vec!["reef.rs".to_owned()]));
        assert!(misfits(at, "HEAD", moved).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
