//! Git kept beside a folder and not in it: its repository is elsewhere, so the folder gets no `.git`
//! and one it has of its own is never read or written. The person's git settings are left out: their
//! hooks, signing and filters are not for what Mesa keeps by itself.

use std::path::{Path, PathBuf};

use crate::cli::output::Failure;

/// The one branch there is.
pub const BRANCH: &str = "refs/heads/vault";
/// In a copy, the other computer's newest commit as it came.
pub const THERE: &str = "refs/there";
/// In a copy, the other computer's commit that was laid out last.
pub const LAID: &str = "refs/laid";

/// How long a run may take, a big first copy over a slow network included.
const SECONDS: u64 = 30 * 60;

const SETTINGS: [&str; 9] = [
    "core.hooksPath=/dev/null",
    "core.excludesFile=/dev/null",
    "core.autocrlf=false",
    "core.fileMode=false",
    // A link in a note folder would have a reader follow it on the other computer.
    "core.symlinks=false",
    // Names stay as the other computer wrote them.
    "core.precomposeUnicode=false",
    "core.quotePath=false",
    "fetch.fsckObjects=true",
    "protocol.ext.allow=never",
];

#[derive(Clone)]
pub struct KeptGit {
    pub dir: PathBuf,
    pub folder: PathBuf,
    /// What git holds the folder's files against.
    pub index: PathBuf,
    /// The command git reaches the other computer with.
    pub ssh: Option<String>,
}

/// Makes `dir`, and what is above it, for this user alone. One that is there stays as it is.
pub fn private_folder(dir: &Path) -> Result<(), Failure> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(|e| Failure::internal(format!("cannot make {}: {e}", dir.display())))
}

impl KeptGit {
    /// The repository at `dir` for `folder`, made when it is not there.
    pub fn open(dir: &Path, folder: &Path, ssh: Option<String>) -> Result<KeptGit, Failure> {
        let git = KeptGit {
            dir: dir.to_owned(),
            folder: folder.to_owned(),
            index: dir.join("index"),
            ssh,
        };
        if !dir.join("HEAD").exists() {
            private_folder(dir)?;
            git.run(&["init", "-q", "--bare", "--initial-branch=vault"])?;
        }
        // Before the person's own attributes and a vault's: each file stays byte for byte.
        std::fs::create_dir_all(dir.join("info"))
            .and_then(|()| {
                let plain = "* -text -eol -ident -filter -working-tree-encoding\n";
                std::fs::write(dir.join("info/attributes"), plain)
            })
            .map_err(|e| Failure::internal(format!("cannot write in {}: {e}", dir.display())))?;
        Ok(git)
    }

    /// Git's output, or its own words for why not.
    pub fn run(&self, args: &[&str]) -> Result<String, Failure> {
        self.run_with(args, b"")
    }

    pub fn run_with(&self, args: &[&str], input: &[u8]) -> Result<String, Failure> {
        let dir = self.dir.to_string_lossy();
        let folder = self.folder.to_string_lossy();
        let index = self.index.to_string_lossy();
        let init = args.first() == Some(&"init");
        let mut env = vec![
            ("GIT_DIR", &*dir),
            ("GIT_INDEX_FILE", &*index),
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_COUNT", "0"),
            ("GIT_CONFIG_PARAMETERS", ""),
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_AUTHOR_NAME", "Mesa"),
            ("GIT_AUTHOR_EMAIL", "mesa@localhost"),
            ("GIT_COMMITTER_NAME", "Mesa"),
            ("GIT_COMMITTER_EMAIL", "mesa@localhost"),
            ("LC_ALL", "C"),
        ];
        if let Some(ssh) = &self.ssh {
            env.extend([
                ("GIT_SSH_COMMAND", ssh.as_str()),
                ("GIT_SSH_VARIANT", "ssh"),
                ("GIT_ALLOW_PROTOCOL", "ssh"),
            ]);
        }
        // A bare repository takes no folder while it is made.
        if !init {
            env.push(("GIT_WORK_TREE", &*folder));
        }
        let mut words: Vec<&str> = SETTINGS.iter().flat_map(|s| ["-c", s]).collect();
        if !init {
            words.extend(["-C", &*folder]);
        }
        words.extend(args);
        let ran = crate::shared::process::run_input_env("git", &words, SECONDS, input, &env)
            .ok_or_else(|| Failure::internal("git did not start, or did not end"))?;
        match ran.ok {
            true => Ok(ran.stdout),
            false => Err(Failure::internal(format!(
                "git {} failed: {}",
                args.first().unwrap_or(&""),
                ran.detail().unwrap_or_default()
            ))),
        }
    }

    /// The commit `name` stands for; none when there is none yet.
    pub fn commit(&self, name: &str) -> Option<String> {
        let name = format!("{name}^{{commit}}");
        let read = self.run(&["rev-parse", "--verify", "-q", &name]).ok()?;
        Some(read.trim().to_owned())
    }

    /// Takes away what a git that was killed left locked: callers hold a lock of their own.
    pub fn unlock(&self) {
        for locked in ["index", "next", "HEAD", BRANCH, THERE, LAID] {
            let _ = std::fs::remove_file(self.dir.join(format!("{locked}.lock")));
        }
    }

    /// What is in `folder` now as a commit, when it differs from the last; the newest commit. Files
    /// the vault keeps for itself (Obsidian's settings with its plugins, the bin) are left out, and
    /// one the person's .gitignore names is not.
    ///
    /// shortcut: a git repository inside the folder is kept as its commit alone, without its files;
    /// upgrade when people keep repositories in a vault.
    ///
    /// One that git cannot read fails it when `all` must be there, and else keeps the state it had, so it
    /// does not hold up the others.
    pub fn keep(&self, all: bool) -> Result<Option<String>, Failure> {
        self.unlock();
        let left_out: Vec<String> = super::scope::INTERNALS
            .iter()
            .flat_map(|name| {
                [
                    format!(":(exclude,icase,glob)**/{name}"),
                    format!(":(exclude,icase,glob)**/{name}/**"),
                ]
            })
            .collect();
        let mut add = vec!["add", "-A", "-f"];
        if !all {
            add.push("--ignore-errors");
        }
        add.extend(["--", "."]);
        add.extend(left_out.iter().map(String::as_str));
        let added = self.run(&add);
        if all {
            added?;
        }
        let last = self.commit("HEAD");
        let tree = self.run(&["write-tree"])?;
        let kept = self.run(&["rev-parse", "--verify", "-q", "HEAD^{tree}"]);
        if last.is_some() && kept.is_ok_and(|kept| kept == tree) {
            return Ok(last);
        }
        self.run(&[
            "commit",
            "-q",
            "--no-verify",
            "--no-gpg-sign",
            "--allow-empty",
            "-m",
            "The vault as it was",
        ])?;
        Ok(self.commit("HEAD"))
    }
}
