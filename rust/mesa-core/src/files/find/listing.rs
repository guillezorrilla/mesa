//! The files of a checkout, each with its git status, kept on disk for a moment: every letter typed in
//! Quick Open is a command of its own, and Git takes longer to list a big repository than to rank it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::cli::output::Failure;
use crate::files::marks::{Marks, letter_of, status_of};

/// How long a kept listing answers for. Opening Quick Open lists again.
const FRESH: Duration = Duration::from_secs(30);
/// How long one nobody asks for is kept, as of a worktree that is gone.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);
/// Between two files. No path has it.
const END: char = '\0';
/// The letter of a file with nothing to say of it.
const CLEAN: char = ' ';

/// Which files: those git knows or would add, or those it ignores.
#[derive(Clone, Copy)]
pub enum Which {
    Known,
    Ignored,
}

/// A listing's text: each file's status letter, then its path.
pub struct Listing(String);

pub struct File<'a> {
    pub letter: char,
    pub path: &'a str,
}

impl Listing {
    /// The files of the checkout at `root`, from `kept` when they were listed a moment ago and
    /// `again` does not ask for new ones.
    pub fn read(root: &str, kept: &Path, which: Which, again: bool) -> Result<Listing, Failure> {
        let file = kept_file(root, kept, which);
        if !again && let Some(text) = fresh(&file) {
            return Ok(Listing(text));
        }
        let listing = match which {
            Which::Known => Listing::known(root, &Marks::read(root)?)?,
            Which::Ignored => Listing::ignored(root)?,
        };
        // Not kept, it is only listed again.
        let _ = std::fs::create_dir_all(kept);
        remove_old(kept);
        let _ = crate::shared::state::write_atomic(&file, listing.0.as_bytes(), 0o600);
        Ok(listing)
    }

    pub fn known(root: &str, marks: &Marks) -> Result<Listing, Failure> {
        let args = [
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--deduplicate",
        ];
        let listed = crate::git::command::must(root, &args, "cannot list the files", 15)?;
        Ok(Listing::of(&listed, |path| {
            let change = marks.change(path);
            change.map_or(CLEAN, |change| letter_of(status_of(change)))
        }))
    }

    fn ignored(root: &str) -> Result<Listing, Failure> {
        let args = [
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
        ];
        let listed = crate::git::command::must(root, &args, "cannot list the ignored files", 30)?;
        Ok(Listing::of(&listed, |_| letter_of("ignored")))
    }

    fn of(listed: &str, letter: impl Fn(&str) -> char) -> Listing {
        let mut text = String::with_capacity(listed.len() * 2);
        // Another repository's folder ends with a slash.
        for path in listed
            .split(END)
            .filter(|p| !p.is_empty() && !p.ends_with('/'))
        {
            text.push(letter(path));
            text.push_str(path);
            text.push(END);
        }
        Listing(text)
    }

    pub fn files(&self) -> impl Iterator<Item = File<'_>> {
        self.0.split_terminator(END).filter_map(|entry| {
            let letter = entry.chars().next()?;
            let path = &entry[letter.len_utf8()..];
            Some(File { letter, path })
        })
    }
}

pub(super) fn kept_file(root: &str, kept: &Path, which: Which) -> PathBuf {
    let hash = crate::shared::hash::sha256(root.as_bytes());
    let kind = match which {
        Which::Known => "known",
        Which::Ignored => "ignored",
    };
    kept.join(format!("{}.{kind}", &hash[..16]))
}

fn remove_old(kept: &Path) {
    for file in std::fs::read_dir(kept).into_iter().flatten().flatten() {
        let path = file.path();
        let kind = path.extension().unwrap_or_default();
        let listing = kind == "known" || kind == "ignored";
        let written = file.metadata().and_then(|at| at.modified()).ok();
        let old = written
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age > OLD);
        if listing && old {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn fresh(file: &Path) -> Option<String> {
    let written = std::fs::metadata(file).ok()?.modified().ok()?;
    let fresh = written.elapsed().is_ok_and(|age| age < FRESH);
    fresh.then(|| std::fs::read_to_string(file).ok()).flatten()
}
