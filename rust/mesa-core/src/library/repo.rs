//! The bare copy of a Company library's repository a profile keeps: its main branch and its approval
//! marks fetched into refs of Mesa's own, and read as they are, with no attribute, hook, replacement
//! or checkout in between.

use std::path::{Path, PathBuf};

use crate::library::content::File;

/// Git's settings for each call: nothing of the repository's or the person's runs or changes objects.
const SETTINGS: [&str; 13] = [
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
/// gh's sign-in, for a person whose git has none of its own for GitHub.
const GH: [&str; 2] = [
    "-c",
    "credential.https://github.com.helper=!gh auth git-credential",
];
const MAIN: &str = "refs/library/main";
const MARKS: &str = "refs/library/marks/";
const FILES: usize = 5_000;
const FILE_BYTES: usize = 10 << 20;
const ALL_BYTES: usize = 50 << 20;

pub struct Repo {
    dir: PathBuf,
}

/// A file in a commit's tree, before its bytes are read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub path: String,
    mode: String,
    blob: String,
    size: usize,
}

pub struct Commit {
    pub id: String,
    pub parents: usize,
    pub address: String,
    pub name: String,
    pub subject: String,
}

impl Repo {
    /// The copy in `dir`, made empty when it is not there.
    pub fn open(dir: &Path) -> Option<Repo> {
        let repo = Repo { dir: dir.into() };
        if !dir.join("HEAD").exists() {
            std::fs::create_dir_all(dir).ok()?;
            repo.text(&["init", "-q", "--bare"])?;
        }
        Some(repo)
    }

    fn bytes(&self, args: &[&str], input: Option<&str>) -> Option<Vec<u8>> {
        let dir = format!("--git-dir={}", self.dir.display());
        let all = [&[dir.as_str()], &SETTINGS[..], args].concat();
        let (ok, out) = crate::shared::process::run_bytes("git", &all, 60, input)??;
        ok.then_some(out)
    }

    fn text(&self, args: &[&str]) -> Option<String> {
        String::from_utf8(self.bytes(args, None)?).ok()
    }

    /// The main branch and the marks as `url` has them; git's own words when it cannot be reached.
    /// A mark that was moved at the host is refused by git, and the one here stays.
    pub fn fetch(&self, url: &str) -> Result<(), String> {
        let dir = format!("--git-dir={}", self.dir.display());
        let run = |spec: &str| {
            let fetch = [
                "fetch",
                "-q",
                "--no-tags",
                "--no-write-fetch-head",
                url,
                spec,
            ];
            let all = [&[dir.as_str()], &SETTINGS[..], &GH[..], &fetch[..]].concat();
            crate::shared::process::run_input_env(
                "git",
                &all,
                120,
                b"",
                &[("GIT_TERMINAL_PROMPT", "0")],
            )
        };
        let ran = run(&format!("+refs/heads/main:{MAIN}")).ok_or("git took too long")?;
        if !ran.ok {
            let said = crate::shared::untrusted::clean(ran.detail().unwrap_or_default());
            return Err(said.chars().take(300).collect());
        }
        // Its failure is a mark that moved, or no answer: the marks here are checked either way.
        let _ = run(&format!("refs/tags/approved-*:{MARKS}approved-*"));
        Ok(())
    }

    /// Each mark's number and tag object, in order. One that is no tag object, or whose number is
    /// not written the one way, is none.
    pub fn marks(&self) -> Vec<(u32, String)> {
        let format = "--format=%(objecttype) %(objectname) %(refname)";
        let refs = self.text(&["for-each-ref", format, MARKS]);
        let mut found: Vec<(u32, String)> = refs
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let (tag, name) = line.strip_prefix("tag ")?.split_once(' ')?;
                let number = name.strip_prefix(MARKS)?.strip_prefix("approved-")?;
                let n: u32 = number.parse().ok()?;
                (n.to_string() == number).then(|| (n, tag.to_owned()))
            })
            .collect();
        found.sort();
        found
    }

    pub fn tag(&self, object: &str) -> Option<String> {
        self.text(&["cat-file", "tag", object])
    }

    /// Whether `commit` is in the main branch as the host last had it.
    pub fn in_main(&self, commit: &str) -> bool {
        self.follows(commit, MAIN)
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

    /// Those after `from` up to `to` that changed the file `path`.
    pub fn commits_of(&self, path: &str, from: &str, to: &str) -> Option<Vec<Commit>> {
        self.log(&["--full-history", &format!("{from}..{to}"), "--", path])
    }

    fn log(&self, of: &[&str]) -> Option<Vec<Commit>> {
        // No .mailmap: %ae is the address the commit holds.
        let format = "--format=%H%x00%P%x00%ae%x00%an%x00%s";
        let log = [&["log", "--no-show-signature", format][..], of].concat();
        self.text(&log)?
            .lines()
            .map(|line| match line.split('\0').collect::<Vec<_>>()[..] {
                [id, parents, address, name, subject] => Some(Commit {
                    id: id.into(),
                    parents: parents.split_whitespace().count(),
                    address: address.into(),
                    name: name.into(),
                    subject: subject.into(),
                }),
                _ => None,
            })
            .collect()
    }

    /// Every file of `commit`; the words for a tree that holds anything but plain files, or too much.
    pub fn tree(&self, commit: &str) -> Result<Vec<Entry>, String> {
        let listed = self
            .bytes(&["ls-tree", "-r", "-z", "-l", "--full-tree", commit], None)
            .ok_or("its files do not read")?;
        let listed =
            String::from_utf8(listed).map_err(|_| "it holds a file name that is not text")?;
        let mut found = Vec::new();
        for line in listed.split_terminator('\0') {
            let (about, path) = line.split_once('\t').ok_or("its files do not read")?;
            let about: Vec<&str> = about.split_whitespace().collect();
            let [mode, kind, blob, size] = about[..] else {
                return Err("its files do not read".into());
            };
            if kind != "blob" || !["100644", "100755"].contains(&mode) {
                return Err(format!(
                    "it holds a link or a submodule, {}",
                    path.escape_debug()
                ));
            }
            found.push(Entry {
                path: path.into(),
                mode: mode.into(),
                blob: blob.into(),
                size: size.parse().map_err(|_| "its files do not read")?,
            });
        }
        let total: usize = found.iter().map(|e| e.size).sum();
        if found.len() > FILES || total > ALL_BYTES || found.iter().any(|e| e.size > FILE_BYTES) {
            return Err("it is larger than a library may be".into());
        }
        Ok(found)
    }

    /// The bytes of `entries`, exactly as committed.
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
            files.push(File {
                path: entry.path.clone(),
                executable: entry.mode == "100755",
                bytes: bytes.to_vec(),
            });
        }
        rest.is_empty().then_some(files)
    }
}
