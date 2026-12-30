//! Bounded, offline reads for API contracts and workspace handoffs.
use crate::cli::output::Failure;
use crate::git::command::{MOST, offline};
use crate::projects::files::checked_file;
use std::{io::Read, path::Path};

pub(super) const LIMIT: u64 = MOST;
pub(super) const INVALID: &str = "Choose JSON or YAML files within this repository. Remote references and symlinks are unsupported.";
const MISSING: &str =
    "Cannot read the local revision or file. Check the repository, paths and commit.";
pub(super) fn git(root: &str, args: &[&str]) -> Result<String, Failure> {
    offline(root, &[&["--literal-pathspecs"], args].concat(), 5)
        .filter(|ran| ran.ok)
        .map(|ran| ran.stdout)
        .ok_or_else(|| Failure::usage(MISSING))
}

pub(super) fn repository(path: &str) -> Result<String, Failure> {
    let root = Path::new(path)
        .canonicalize()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
        .filter(|_| Path::new(path).is_absolute())
        .ok_or_else(|| Failure::usage("Enter the absolute path to a local Git repository."))?;
    if git(&root, &["rev-parse", "--show-toplevel"])?.trim_end() != root {
        return Err(Failure::usage("Select the root of the Git checkout."));
    }
    Ok(root)
}

pub(super) fn pin(root: &str, rev: &str) -> Result<String, Failure> {
    if rev.is_empty()
        || rev.starts_with('-')
        || !rev
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._/~^".contains(&b))
    {
        return Err(Failure::usage("Enter a local branch, tag or commit."));
    }
    Ok(git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{rev}^{{commit}}"),
        ],
    )?
    .trim()
    .to_owned())
}

pub(super) fn require_untracked(root: &str, path: &str) -> Result<(), Failure> {
    if !git(root, &["ls-files", "--stage", "--", path])?.is_empty() {
        return Err(Failure::new(
            "conflict",
            "The file is tracked or conflicted. Choose a new name.",
        ));
    }
    Ok(())
}

pub(super) fn read(root: &str, path: &str, revision: Option<&str>) -> Result<String, Failure> {
    if let Some(commit) = revision {
        return git(root, &["cat-file", "blob", &format!("{commit}:{path}")]);
    }
    if !git(root, &["ls-files", "-u", "--", path])?.is_empty() {
        return Err(Failure::new(
            "conflict",
            "Resolve Git conflicts in the file before reviewing.",
        ));
    }
    let file = checked_file(root, path)
        .and_then(Result::ok)
        .ok_or_else(|| Failure::usage(INVALID))?;
    let mut text = String::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(LIMIT + 1).read_to_string(&mut text))
        .map_err(|_| Failure::usage(MISSING))?;
    if text.len() > LIMIT as usize {
        return Err(Failure::usage("Choose a file up to 8 MiB."));
    }
    Ok(text)
}
