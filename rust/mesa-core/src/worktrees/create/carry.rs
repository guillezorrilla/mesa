//! worktrees/carry.ts `carryEntries`: ignored, untracked files and folders a new worktree copies
//! from its checkout, as APFS clones where it can, within `CARRY_BUDGET`.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use crate::cli::output::Failure;

/// `CARRY_BUDGET`: bytes and entries of a plain copy, entries of every carry.
const BYTES: u64 = 2 * 1024 * 1024 * 1024;
const ENTRIES: u64 = 50_000;
const CLONE_ENTRIES: u64 = 250_000;
const CLONE_SECONDS: u64 = 120;

struct Left {
    bytes: u64,
    entries: u64,
    clone_entries: u64,
}

/// `carryEntries`: the warning of a carry stopped at its budget, or the refusal of an unsafe entry.
pub fn carry_entries(
    repo: &str,
    worktree: &str,
    entries: &[String],
) -> Option<Result<Option<String>, Failure>> {
    let mut sources = Vec::new();
    for entry in entries {
        match source(repo, worktree, entry)? {
            Ok(source) => sources.push(source),
            Err(failure) => return Some(Err(failure)),
        }
    }
    let clone = !entries.is_empty() && same_apfs_volume(repo, worktree)?;
    let mut left = Left {
        bytes: BYTES,
        entries: ENTRIES,
        clone_entries: CLONE_ENTRIES,
    };
    for (index, (entry, source)) in entries.iter().zip(&sources).enumerate() {
        let over = match carry_entry(source, worktree, entry, &mut left, clone)? {
            Ok(over) => over,
            Err(failure) => return Some(Err(failure)),
        };
        if let Some(over) = over {
            let rest = entries.len() - index - 1;
            let which = if rest > 0 {
                format!("it and {rest} after it were")
            } else {
                "it was".to_owned()
            };
            return Some(Ok(Some(format!(
                "carry stopped at {entry}: {over}; {which} not carried"
            ))));
        }
    }
    Some(Ok(None))
}

/// `carrySource`: `entry` in `repo`, a local file or folder, inside it, ignored and untracked.
fn source(repo: &str, worktree: &str, entry: &str) -> Option<Result<String, Failure>> {
    let refuse = |m: String| Some(Err(Failure::new("usage", m)));
    let source = format!("{repo}/{entry}");
    let local = fs::symlink_metadata(&source)
        .is_ok_and(|m| !m.file_type().is_symlink() && (m.is_file() || m.is_dir()));
    if !local {
        return refuse(format!("{entry} is not a local file or folder to carry"));
    }
    let actual = fs::canonicalize(&source).ok()?;
    let root = fs::canonicalize(repo).ok()?;
    let target = fs::canonicalize(worktree).ok()?;
    // path.relative from the checkout: empty, or starting with "..", is unsafe.
    let within = actual
        .strip_prefix(&root)
        .ok()
        .and_then(Path::to_str)
        .unwrap_or("..");
    let inside_target = target
        .to_str()?
        .starts_with(&format!("{}/", actual.to_str()?));
    if within.is_empty() || within.starts_with("..") || inside_target {
        return refuse(format!("{entry} is not safe to carry"));
    }
    let ask = |args: &[&str]| crate::git::command::command(repo, args, 5);
    let ignored = match ask(&["check-ignore", "-q", "--", entry]) {
        Ok(ran) => ran.ok,
        Err(failed) => return Some(Err(Failure::new(failed.code, failed.message))),
    };
    let tracked = match ask(&["ls-files", "--cached", "--", entry]) {
        Ok(ran) => ran,
        Err(failed) => return Some(Err(Failure::new(failed.code, failed.message))),
    };
    if !ignored || !tracked.ok || !tracked.stdout.trim().is_empty() {
        return refuse(format!("{entry} must be ignored and untracked to carry"));
    }
    Some(Ok(source))
}

/// `sameApfsVolume`: one device, and df's device an APFS volume to diskutil; a failed probe is no.
fn same_apfs_volume(repo: &str, worktree: &str) -> Option<bool> {
    if fs::metadata(repo).ok()?.dev() != fs::metadata(worktree).ok()?.dev() {
        return Some(false);
    }
    let device = crate::shared::process::run("/bin/df", &["-P", repo], 5)
        .filter(|r| r.ok)
        .and_then(|r| {
            let line = r.stdout.trim().split('\n').nth(1)?.trim().to_owned();
            Some(line.split_whitespace().next()?.to_owned())
        });
    let Some(device) = device else {
        return Some(false);
    };
    let info = crate::shared::process::run("/usr/sbin/diskutil", &["info", "-plist", &device], 5);
    Some(info.is_some_and(|r| r.ok && apfs(&r.stdout)))
}

/// `/<key>FilesystemType<\/key>\s*<string>apfs<\/string>/`.
fn apfs(plist: &str) -> bool {
    plist
        .match_indices("<key>FilesystemType</key>")
        .any(|(at, key)| {
            plist[at + key.len()..]
                .trim_start_matches(crate::shared::formats::schema::is_js_space)
                .starts_with("<string>apfs</string>")
        })
}

/// `measure`: bytes and entries under `source`, `None` past `cap` entries.
fn measure(source: &str, cap: u64) -> Option<(u64, u64)> {
    let (mut bytes, mut entries) = (0u64, 0u64);
    let mut pending = vec![std::path::PathBuf::from(source)];
    while let Some(path) = pending.pop() {
        let Ok(stat) = fs::symlink_metadata(&path) else {
            continue;
        };
        entries += 1;
        if entries > cap {
            return None;
        }
        if stat.is_dir() {
            for item in fs::read_dir(&path).ok()? {
                pending.push(item.ok()?.path());
            }
        } else if !stat.file_type().is_symlink() {
            bytes += stat.len();
        }
    }
    Some((bytes, entries))
}

/// `carryEntry`: `source` carried within what is left, or which limit it would pass.
fn carry_entry(
    source: &str,
    worktree: &str,
    entry: &str,
    left: &mut Left,
    clone: bool,
) -> Option<Result<Option<String>, Failure>> {
    let Some((bytes, entries)) = measure(
        source,
        if clone {
            left.clone_entries
        } else {
            left.entries
        },
    ) else {
        return Some(Ok(Some(if clone {
            "the carry would pass 250,000 entries".to_owned()
        } else {
            "a plain copy would pass 50,000 entries".to_owned()
        })));
    };
    let to = match crate::projects::files::create_checked(worktree, entry)? {
        Ok(to) => to,
        Err((code, message)) => return Some(Err(Failure::new(code, message))),
    };
    if clone {
        match crate::shared::process::exec_at(
            "/bin/cp",
            &["-c", "-R", "-n", source, &to],
            CLONE_SECONDS,
            None,
            None,
        )? {
            crate::shared::process::Outcome::Done(_) => {
                left.clone_entries -= entries;
                return Some(Ok(None));
            }
            outcome => {
                let _ = fs::remove_dir_all(&to).or_else(|_| fs::remove_file(&to));
                if matches!(outcome, crate::shared::process::Outcome::TimedOut(_)) {
                    return Some(Ok(Some(format!("the copy took over {CLONE_SECONDS} s"))));
                }
            }
        }
    }
    if entries > left.entries {
        return Some(Ok(Some(
            "a plain copy would pass 50,000 entries".to_owned(),
        )));
    }
    if bytes > left.bytes {
        return Some(Ok(Some("a plain copy would pass 2 GiB".to_owned())));
    }
    left.entries -= entries;
    left.bytes -= bytes;
    left.clone_entries -= entries;
    copy(Path::new(source), Path::new(&to))?;
    Some(Ok(None))
}

/// `cpSync` recursive, links kept verbatim, nothing overwritten: each file with its mode, each
/// folder made then given its source's mode.
fn copy(from: &Path, to: &Path) -> Option<()> {
    use std::os::unix::fs::PermissionsExt;
    let stat = fs::symlink_metadata(from).ok()?;
    if stat.file_type().is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from).ok()?, to).ok()?;
    } else if stat.is_dir() {
        fs::create_dir(to).ok()?;
        for item in fs::read_dir(from).ok()? {
            let item = item.ok()?;
            copy(&item.path(), &to.join(item.file_name()))?;
        }
        fs::set_permissions(to, fs::Permissions::from_mode(stat.mode() & 0o7777)).ok()?;
    } else {
        if to.symlink_metadata().is_ok() {
            return None;
        }
        fs::copy(from, to).ok()?;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_apfs_plist() {
        assert!(apfs(
            "<dict><key>FilesystemType</key>\n\t<string>apfs</string>"
        ));
        assert!(!apfs("<key>FilesystemType</key><string>hfs</string>"));
    }
}
