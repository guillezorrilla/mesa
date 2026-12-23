//! The history in the copy of a Company library's repository (repo/mod.rs): its main branch, and which commits
//! came after another or changed a path.

use std::collections::HashMap;

use crate::library::repo::{MAIN, Repo};

pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub name: String,
    pub subject: String,
    /// When it says it was made, in seconds.
    pub at: i64,
}

impl Repo {
    /// The newest commit of the main branch as the host last had it.
    pub fn main(&self) -> Option<String> {
        let id = self.text(&["rev-parse", "--verify", "--quiet", MAIN])?;
        Some(id.trim().to_owned())
    }

    /// Whether `commit` is in the main branch as the host last had it.
    pub fn in_main(&self, commit: &str) -> bool {
        self.follows(commit, MAIN)
    }

    /// Whether `commit` itself holds a list of people that the one before it did not.
    pub fn starts(&self, commit: &str) -> bool {
        let last = self.log(&["--full-history", "-1", commit, "--", "people"]);
        last.is_some_and(|found| found.first().is_some_and(|c| c.id == commit))
    }

    /// Whether the library was started again after `start`.
    pub fn started_again(&self, start: &str) -> bool {
        let since = format!("{start}..{MAIN}");
        let found = self.log(&["--full-history", "--no-merges", &since, "--", "people"]);
        found.is_none_or(|commits| !commits.is_empty())
    }

    /// Whether `commit`, or one before it, holds or held a list of people; none when it is not here.
    pub fn had_people(&self, commit: &str) -> Option<bool> {
        let found = self.log(&["--full-history", "-1", commit, "--", "people"])?;
        Some(!found.is_empty())
    }

    /// The commits the main branch had one after the other from `start`, which is not among them, to
    /// `tip`, the newest first; with `paths` the ones that changed something at one of them.
    pub fn changed(&self, start: &str, tip: &str, paths: &[&str]) -> Option<Vec<Commit>> {
        let range = format!("{start}..{tip}");
        self.log(&[&["--first-parent", &range, "--"], paths].concat())
    }

    /// The newest commit up to `tip` that changed each file in `folder`, by path. A merge changes none by
    /// itself: who wrote what it brought did.
    pub fn last_changes(&self, tip: &str, folder: &str) -> Option<HashMap<String, Commit>> {
        let format = "--format=%x00%H%x00%an%x00%ct";
        let args = ["-c", "core.quotePath=false", "log", "--no-show-signature"];
        let of = ["--name-only", "--no-renames", format, tip, "--", folder];
        let text = self.said(&[&args[..], &of].concat())?;
        let parts: Vec<&str> = text.split('\0').skip(1).collect();
        let mut found = HashMap::new();
        for [id, name, rest] in parts.as_chunks().0 {
            let (at, files) = rest.split_once('\n').unwrap_or((rest, ""));
            for file in files.lines().filter(|line| !line.is_empty()) {
                found.entry(file.to_owned()).or_insert(Commit {
                    id: (*id).into(),
                    parents: Vec::new(),
                    name: (*name).into(),
                    subject: String::new(),
                    at: at.parse().ok()?,
                });
            }
        }
        Some(found)
    }

    pub fn follows(&self, before: &str, after: &str) -> bool {
        self.bytes(&["merge-base", "--is-ancestor", before, after], None)
            .is_some()
    }

    /// The commits after `from` up to `to`, the newest first; every one up to `to` without `from`.
    pub fn commits(&self, from: Option<&str>, to: &str) -> Option<Vec<Commit>> {
        let range = from.map_or(to.to_owned(), |from| format!("{from}..{to}"));
        self.log(&[&range, "--"])
    }

    /// What git says of commits, whose names and subjects need not be UTF-8. What a signature is over is
    /// read by `message` and `tag`, which take nothing else.
    fn said(&self, args: &[&str]) -> Option<String> {
        let bytes = self.bytes(args, None)?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn log(&self, of: &[&str]) -> Option<Vec<Commit>> {
        let format = "--format=%H%x00%P%x00%an%x00%ct%x00%s";
        let log = [&["log", "--no-show-signature", format][..], of].concat();
        self.said(&log)?
            .lines()
            .map(|line| match line.split('\0').collect::<Vec<_>>()[..] {
                [id, parents, name, at, subject] => Some(Commit {
                    id: id.into(),
                    parents: parents.split_whitespace().map(str::to_owned).collect(),
                    name: name.into(),
                    subject: subject.into(),
                    at: at.parse().ok()?,
                }),
                _ => None,
            })
            .collect()
    }
}
