//! A patch cut into its files (patch-files.ts), each with its counts and what it is known by.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// One file's part of a patch (patch-files.ts PatchFile).
pub struct PatchFile {
    pub path: String,
    pub lines: Vec<String>,
    added: usize,
    removed: usize,
    pub rev: String,
}

impl PatchFile {
    /// The file as a list shows it, its lines left out.
    pub fn row(&self) -> Value {
        json!({"path": self.path, "added": self.added, "removed": self.removed, "rev": self.rev})
    }
}

/// patch-files.ts `patchFiles`: a patch cut at each `diff --git` header, with its counts.
pub fn patch_files(patch: &str) -> Vec<PatchFile> {
    if patch.is_empty() {
        return Vec::new();
    }
    let patch = patch.strip_suffix('\n').unwrap_or(patch);
    let mut parts: Vec<String> = Vec::new();
    for line in patch.split('\n') {
        match parts.last_mut() {
            Some(part) if !line.starts_with("diff --git ") => {
                part.push('\n');
                part.push_str(line);
            }
            _ => parts.push(line.to_owned()),
        }
    }
    parts
        .into_iter()
        .map(|part| {
            let lines: Vec<String> = part.split('\n').map(str::to_owned).collect();
            let rows = diff_lines(&lines).0;
            let count = |kind: &str| rows.iter().filter(|r| r["kind"] == kind).count();
            let rev: String = Sha256::digest(part.as_bytes())
                .iter()
                .take(8)
                .map(|b| format!("{b:02x}"))
                .collect();
            PatchFile {
                path: path_of(&lines),
                added: count("add"),
                removed: count("del"),
                lines,
                rev,
            }
        })
        .collect()
}

/// diff-lines.ts `diffLines` from the start: the rows and where the lines after them start.
pub(crate) fn diff_lines(lines: &[String]) -> (Vec<Value>, Value) {
    let start = json!({"old": 0, "new": 0, "inHunk": false});
    let read = diff_lines::port::diff_lines(lines.to_vec(), start.clone()).unwrap_or_default();
    let rows = read["rows"].as_array().cloned().unwrap_or_default();
    let next = read.get("next").cloned().unwrap_or(start);
    (rows, next)
}

/// The numbers of the lines that `hunk` has on `side`, `old` or `new`.
pub(crate) fn side_lines<S: AsRef<str>>(hunk: &[S], side: &str) -> Vec<u64> {
    let lines: Vec<String> = hunk.iter().map(|l| l.as_ref().to_owned()).collect();
    let rows = diff_lines(&lines).0;
    rows.iter().filter_map(|row| row[side].as_u64()).collect()
}

/// `patchHunks`: a file's lines split at its `@@` ones, the header before the first and each hunk.
pub(crate) fn patch_hunks<S: AsRef<str>>(lines: &[S]) -> (&[S], Vec<&[S]>) {
    let starts = |line: &S| line.as_ref().starts_with("@@");
    let first = lines.iter().position(starts).unwrap_or(lines.len());
    let (header, hunks) = lines.split_at(first);
    let hunks = hunks.chunk_by(|_, next| !starts(next)).collect();
    (header, hunks)
}

/// patch-files.ts `pathOf`: the new path, the old one when deleted, else the header's.
fn path_of(lines: &[String]) -> String {
    let hunk = lines
        .iter()
        .position(|l| l.starts_with("@@"))
        .unwrap_or(lines.len());
    let header = &lines[..hunk];
    let side = |sign: &str| {
        header
            .iter()
            .find(|l| l.starts_with(sign) && !l.ends_with("/dev/null"))
            .map(|l| l.chars().skip(6).collect::<String>())
    };
    let unquote = |p: String| match p.strip_prefix('"').and_then(|p| p.strip_suffix('"')) {
        Some(inner) => inner.to_owned(),
        None => p,
    };
    if let Some(named) = side("+++ ")
        .or_else(|| side("--- "))
        .filter(|n| !n.is_empty())
    {
        return unquote(named);
    }
    let first = lines.first().cloned().unwrap_or_default();
    // /^diff --git "?a\/.*"? "?b\/(.*?)"?$/
    first
        .strip_prefix("diff --git ")
        .and_then(|rest| {
            rest.rfind(" b/")
                .or_else(|| rest.rfind(" \"b/"))
                .map(|at| &rest[at..])
        })
        .map(|tail| {
            let tail = tail.trim_start_matches(' ').trim_start_matches('"');
            let name = tail.strip_prefix("b/").unwrap_or(tail);
            name.strip_suffix('"').unwrap_or(name).to_owned()
        })
        .unwrap_or(first)
}

/// A patch of two files, for the cases that cut one.
#[cfg(test)]
pub(crate) const PATCH: &str = "diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1,2 +1,2 @@\n-old\n+new\n same\ndiff --git a/gone.txt b/gone.txt\ndeleted file mode 100644\n--- a/gone.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-x\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_files_cut_and_count() {
        let files = patch_files(PATCH);
        assert_eq!(files.len(), 2);
        assert_eq!(
            (files[0].path.as_str(), files[0].added, files[0].removed),
            ("a.txt", 1, 1)
        );
        assert_eq!(
            (files[1].path.as_str(), files[1].added, files[1].removed),
            ("gone.txt", 0, 1)
        );
        assert_eq!(files[0].rev.len(), 16);
    }
}
