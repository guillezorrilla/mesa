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

/// The first of the patch's paths it may not change.
fn forbidden(numstat: &str) -> Option<&str> {
    let paths = numstat
        .split('\0')
        .filter_map(|row| row.splitn(3, '\t').nth(2));
    paths.into_iter().find(|path| {
        path.split('/').any(|part| {
            let part = folded(part);
            FOLDERS.contains(&&*part) || FILES.contains(&&*part)
        })
    })
}

/// Whether the patch makes or changes a symbolic link or a submodule. A line of a file starts with
/// a space, + or -, so only git's own lines are read here.
fn links(patch: &str) -> bool {
    patch.split(['\n', '\r']).any(|line| {
        let mode = [
            "new file mode ",
            "new mode ",
            "old mode ",
            "deleted file mode ",
        ]
        .iter()
        .find_map(|start| line.strip_prefix(start))
        .or_else(|| line.strip_prefix("index ")?.split(' ').nth(1));
        mode.is_some_and(|mode| {
            let mode = mode.trim().trim_start_matches('0');
            mode.starts_with("12") || mode.starts_with("16")
        })
    })
}

/// Why `patch` cannot go into the checkout at `path`, when it cannot.
pub(crate) fn check(path: &str, patch: &str) -> Result<(), String> {
    if links(patch) {
        return Err("it makes or changes a symbolic link or a submodule".to_owned());
    }
    let changed = git_apply(path, patch, &["--numstat", "-z"])?;
    if let Some(path) = forbidden(&changed) {
        let path = crate::shared::untrusted::short(path, 200).unwrap_or_default();
        return Err(format!(
            "it changes {path}, which an agent, git or an editor obeys"
        ));
    }
    git_apply(path, patch, &["--check"]).map(drop)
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
        let row = |path: &str| format!("1\t0\tcove.rs\0 1\t0\t{path}\0");
        for path in [
            "AGENTS.md",
            "docs/Claude.md",
            ".CLAUDE/settings.json",
            "a/.git/config",
            ".v\u{17f}code/tasks.json",
        ] {
            assert_eq!(forbidden(&row(path)), Some(path));
        }
        assert_eq!(forbidden(&row("src/agents.rs")), None);
    }

    #[test]
    fn links_are_seen_in_every_header_that_names_one() {
        for line in [
            "new file mode 120000",
            "new mode 120000",
            "index 1..2 120000",
            "new file mode 0160000",
        ] {
            assert!(links(&format!("diff --git a/x b/x\n{line}\n")), "{line}");
        }
        assert!(!links("index 1..2 100644\n+new file mode 120000\n"));
    }
}
