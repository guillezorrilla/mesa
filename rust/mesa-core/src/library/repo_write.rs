//! What Mesa makes in its copy of a Company library's repository (repo.rs) before it is sent: files, a
//! tree, a commit, a mark. Nothing here leaves the Mac.

use crate::library::content::File;
use crate::library::host::Account;
use crate::library::repo::{Entry, Repo, SETTINGS};

fn one(bytes: Vec<u8>) -> Option<String> {
    Some(String::from_utf8(bytes).ok()?.trim().to_owned())
}

impl Repo {
    fn fed(&self, args: &[&str], input: &[u8], env: &[(&str, &str)]) -> Option<String> {
        let dir = format!("--git-dir={}", self.dir.display());
        let all = [&[dir.as_str()], &SETTINGS[..], args].concat();
        let ran = crate::shared::process::run_input_env("git", &all, 60, input, env)?;
        ran.ok.then(|| ran.stdout.trim().to_owned())
    }

    /// The entries of `files`, their very bytes kept here.
    pub fn entries(&self, files: &[File]) -> Option<Vec<Entry>> {
        let entry = |file: &File| {
            let args = ["hash-object", "-w", "--no-filters", "--stdin"];
            let blob = self.fed(&args, &file.bytes, &[])?;
            Some(Entry::new(file, blob))
        };
        files.iter().map(entry).collect()
    }

    /// The tree that holds `entries` and nothing else.
    pub fn tree_of(&self, entries: &[Entry]) -> Option<String> {
        let index = self
            .dir
            .join(format!("index-{}", crate::shared::state::uuid()?));
        let env = [("GIT_INDEX_FILE", &*index.to_string_lossy())];
        let line = |e: &Entry| format!("{} {}\t{}\0", e.mode, e.blob, e.path);
        let lines: String = entries.iter().map(line).collect();
        let args = ["update-index", "-z", "--index-info"];
        let tree = self
            .fed(&args, lines.as_bytes(), &env)
            .and_then(|_| self.fed(&["write-tree"], b"", &env));
        let _ = std::fs::remove_file(&index);
        tree
    }

    /// A commit of `tree` after `parent`, by `account`, that says `message` and nothing more.
    pub fn commit(
        &self,
        tree: &str,
        parent: Option<&str>,
        message: &str,
        account: &Account,
    ) -> Option<String> {
        let name = format!("user.name={}", account.login);
        let email = format!("user.email={}", account.address());
        let who = ["-c", &name, "-c", &email, "-c", "commit.gpgSign=false"];
        let after: &[&str] = parent.as_ref().map_or(&[], |_| &["-p"]);
        let parent: Vec<&str> = parent.into_iter().collect();
        let commit = ["commit-tree", "--no-gpg-sign", tree];
        self.fed(
            &[&who[..], &commit, after, &parent].concat(),
            message.as_bytes(),
            &[],
        )
    }

    /// The object of a tag that says `text`, kept here until it is sent.
    pub fn keep_tag(&self, text: &str) -> Option<String> {
        one(self.bytes(&["hash-object", "-t", "tag", "-w", "--stdin"], Some(text))?)
    }
}
