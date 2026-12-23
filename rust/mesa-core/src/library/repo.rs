//! The bare copy of a Company library's repository a profile keeps: its main branch and its marks, in
//! refs of Mesa's own (repo_host.rs brings them), read as they are, with no attribute, hook, replacement
//! or checkout in between.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::library::content::File;
use crate::library::way::Way;

/// Git's settings for each call: nothing of the repository's or the person's runs or changes objects.
pub(super) const SETTINGS: [&str; 13] = [
    "--no-replace-objects",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "gc.auto=0",
    "-c",
    "fetch.fsckObjects=true",
    "-c",
    "fetch.recurseSubmodules=false",
    "-c",
    "protocol.ext.allow=never",
];
pub(super) const MAIN: &str = "refs/library/main";
/// Under tags, where git never replaces one that is here: elsewhere a fetch would, without a `+`.
pub(super) const MARKS: &str = "refs/tags/";
/// The two kinds of marks: an approved version, and a change of roles.
pub const APPROVED: &str = "approved-";
pub const ROLES: &str = "roles-";
const FILES: usize = 5_000;
const FILE_BYTES: usize = 10 << 20;
const ALL_BYTES: usize = 50 << 20;

pub struct Repo {
    pub(super) dir: PathBuf,
    /// By pull requests the repository is the company's own, and may hold more than the library.
    pub way: Way,
}

/// Whether `path` is a part of the library in a repository that may hold more, `out` being what its
/// `library.yaml` leaves out of `skills/`.
fn of_library(path: &str, out: &[String]) -> bool {
    let in_skills = path.strip_prefix("skills/");
    let name = in_skills.map(|rest| rest.split('/').next().unwrap_or_default());
    // Any other file in `bots/` or `vault/` is the company's own, as the rest of its repository is.
    path == "library.yaml"
        || name.is_some_and(|name| !out.iter().any(|left| left == name))
        || crate::library::bots::shelf::name(path).is_some()
        || crate::library::notes::content::name(path).is_some()
}

/// A file in a commit's tree, before its bytes are read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub path: String,
    pub mode: String,
    pub blob: String,
    size: usize,
}

impl Entry {
    pub fn new(file: &File, blob: String) -> Entry {
        Entry {
            path: file.path.clone(),
            mode: if file.executable { "100755" } else { "100644" }.into(),
            blob,
            size: file.bytes.len(),
        }
    }

    /// Whether it is a file, and no link or submodule.
    pub fn is_plain(&self) -> bool {
        ["100644", "100755"].contains(&self.mode.as_str())
    }

    /// Whether it is larger than a file of a library may be.
    pub fn is_large(&self) -> bool {
        self.size > FILE_BYTES
    }
}

pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub name: String,
    pub subject: String,
    /// When it says it was made, in seconds.
    pub at: i64,
}

/// The number in a mark's name, written the one way.
pub(super) fn number(name: &str, kind: &str) -> Option<u32> {
    let number = name.strip_prefix(kind)?;
    let n: u32 = number.parse().ok()?;
    (n.to_string() == number).then_some(n)
}

/// The name git gives an object of `kind` with these bytes.
fn named(kind: &str, bytes: &[u8]) -> String {
    use ring::digest::{Context, SHA1_FOR_LEGACY_USE_ONLY};
    let mut hash = Context::new(&SHA1_FOR_LEGACY_USE_ONLY);
    hash.update(format!("{kind} {}\0", bytes.len()).as_bytes());
    hash.update(bytes);
    let hash = hash.finish();
    hash.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

impl Repo {
    /// The copy in `dir`, made empty when it is not there.
    pub fn open(dir: &Path) -> Option<Repo> {
        let repo = Repo {
            dir: dir.into(),
            way: Way::Signed,
        };
        if !dir.join("HEAD").exists() {
            std::fs::create_dir_all(dir).ok()?;
            repo.text(&["init", "-q", "--bare"])?;
        }
        Some(repo)
    }

    pub(super) fn bytes(&self, args: &[&str], input: Option<&str>) -> Option<Vec<u8>> {
        let dir = format!("--git-dir={}", self.dir.display());
        let all = [&[dir.as_str()], &SETTINGS[..], args].concat();
        let (ok, out) = crate::shared::process::run_bytes("git", &all, 60, input)??;
        ok.then_some(out)
    }

    pub(super) fn text(&self, args: &[&str]) -> Option<String> {
        String::from_utf8(self.bytes(args, None)?).ok()
    }

    /// The number and object of each mark of a kind, in order. One whose number is not written the
    /// one way is none.
    pub fn marks(&self, kind: &str) -> Vec<(u32, String)> {
        let format = "--format=%(objectname) %(refname)";
        let refs = self.text(&["for-each-ref", format, MARKS]);
        let mut found: Vec<(u32, String)> = refs
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let (tag, name) = line.split_once(' ')?;
                Some((number(name.strip_prefix(MARKS)?, kind)?, tag.to_owned()))
            })
            .collect();
        found.sort();
        found
    }

    /// The marks after `last` with every number between them there, and the numbers after the first
    /// that is missing. As no mark is deleted or moved, nobody can add one behind another, or jump
    /// ahead to a number that nothing can follow.
    pub fn line(&self, kind: &str, last: u32) -> (Vec<(u32, String)>, Vec<u32>) {
        let marks = self.marks(kind).into_iter().filter(|(n, _)| *n > last);
        let (line, beyond): (Vec<_>, Vec<_>) = (last..)
            .skip(1)
            .zip(marks)
            .partition(|(due, (n, _))| due == n);
        let line = line.into_iter().map(|(_, mark)| mark).collect();
        (line, beyond.into_iter().map(|(_, (n, _))| n).collect())
    }

    /// A commit's whole message, as it was written.
    pub fn message(&self, commit: &str) -> Option<String> {
        let text = self.text(&["cat-file", "commit", commit])?;
        Some(text.split_once("\n\n")?.1.to_owned())
    }

    pub fn tag(&self, object: &str) -> Option<String> {
        self.text(&["cat-file", "tag", object])
    }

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
    /// `tip`, the newest first.
    pub fn first_parents(&self, start: &str, tip: &str) -> Option<Vec<Commit>> {
        self.log(&["--first-parent", &format!("{start}..{tip}"), "--"])
    }

    /// The ones of those that changed something at one of `paths`.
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
        let text = self.text(&[&args[..], &of].concat())?;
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

    /// What of `tree` is the library's.
    pub fn held(&self, mut tree: Vec<Entry>) -> Vec<Entry> {
        if self.way == Way::PullRequests {
            let out = self.left_out(&tree);
            tree.retain(|e| of_library(&e.path, &out));
        }
        tree
    }

    /// What the `library.yaml` of `tree` leaves out: the company's own there, which no Mac gets.
    pub fn left_out(&self, tree: &[Entry]) -> Vec<String> {
        let about = tree.iter().find(|e| e.path == "library.yaml");
        let text = about.and_then(|e| self.files(std::slice::from_ref(e)));
        let text = text.and_then(|files| String::from_utf8(files.into_iter().next()?.bytes).ok());
        text.map_or(Vec::new(), |text| crate::library::content::left_out(&text))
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

    fn log(&self, of: &[&str]) -> Option<Vec<Commit>> {
        let format = "--format=%H%x00%P%x00%an%x00%ct%x00%s";
        let log = [&["log", "--no-show-signature", format][..], of].concat();
        self.text(&log)?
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

    /// Every file of `commit` as git lists it, whatever it is.
    pub fn listed(&self, commit: &str) -> Result<Vec<Entry>, String> {
        let listed = self
            .bytes(&["ls-tree", "-r", "-z", "-l", "--full-tree", commit], None)
            .ok_or("its files do not read")?;
        let listed =
            String::from_utf8(listed).map_err(|_| "it holds a file name that is not text")?;
        let mut found = Vec::new();
        for line in listed.split_terminator('\0') {
            let (about, path) = line.split_once('\t').ok_or("its files do not read")?;
            let about: Vec<&str> = about.split_whitespace().collect();
            let [mode, _, blob, size] = about[..] else {
                return Err("its files do not read".into());
            };
            found.push(Entry {
                path: path.into(),
                mode: mode.into(),
                blob: blob.into(),
                // A submodule has none.
                size: size.parse().unwrap_or(0),
            });
        }
        Ok(found)
    }

    /// The same of a library; the words for a tree that holds anything but plain files, or too much.
    pub fn tree(&self, commit: &str) -> Result<Vec<Entry>, String> {
        let mut found = self.listed(commit)?;
        let more = self.way == Way::PullRequests;
        let out = if more {
            self.left_out(&found)
        } else {
            Vec::new()
        };
        for entry in &mut found {
            if more && !of_library(&entry.path, &out) {
                entry.size = 0;
                continue;
            }
            let path = entry.path.as_str();
            // It is shown to whoever may approve it.
            if path.contains(char::is_control) || crate::shared::untrusted::seen(path) != path {
                return Err(format!(
                    "it holds a file name that does not show, {}",
                    path.escape_debug()
                ));
            }
            if !entry.is_plain() {
                return Err(format!(
                    "it holds a link or a submodule, {}",
                    path.escape_debug()
                ));
            }
        }
        let total: usize = found.iter().map(|e| e.size).sum();
        let files = found.iter().filter(|e| !more || of_library(&e.path, &out));
        if files.count() > FILES || total > ALL_BYTES || found.iter().any(Entry::is_large) {
            return Err("it is larger than a library may be".into());
        }
        Ok(found)
    }

    /// `tree` of a commit whose own text and whole tree have the names git gave them, for what a person
    /// signs: git reads an object that someone on this Mac wrote under another one's name.
    pub fn sure_tree(&self, commit: &str) -> Result<Vec<Entry>, String> {
        let forged = || "the library's copy on this Mac was changed by something else".to_owned();
        let text = self.bytes(&["cat-file", "commit", commit], None);
        let text = text.filter(|text| named("commit", text) == commit);
        let text = text.ok_or_else(forged)?;
        let tree = text.strip_prefix(b"tree ").and_then(|t| t.get(..40));
        let entries = self.tree(commit)?;
        // A tree's name comes from all that is in it, so the same one made again is the same tree.
        let again = self.tree_of(&entries).ok_or_else(forged)?;
        if tree == Some(again.as_bytes()) {
            Ok(entries)
        } else {
            Err(forged())
        }
    }

    /// The bytes of `entries`, exactly as committed; none when git has others under their names.
    pub fn files(&self, entries: &[Entry]) -> Option<Vec<File>> {
        let input: String = entries.iter().map(|e| format!("{}\n", e.blob)).collect();
        let out = self.bytes(&["cat-file", "--batch"], Some(&input))?;
        let mut rest = &out[..];
        let mut files = Vec::new();
        for entry in entries {
            let head = format!("{} blob {}\n", entry.blob, entry.size);
            rest = rest.strip_prefix(head.as_bytes())?;
            let (bytes, after) = rest.split_at_checked(entry.size)?;
            rest = after.strip_prefix(b"\n")?;
            (named("blob", bytes) == entry.blob).then_some(())?;
            files.push(File {
                path: entry.path.clone(),
                executable: entry.mode == "100755",
                bytes: bytes.to_vec(),
            });
        }
        rest.is_empty().then_some(files)
    }
}
