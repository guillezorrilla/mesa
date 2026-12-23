//! The copy of a machine's vault on this Mac, for reading. It only ever follows the machine: a file
//! that was changed here stops it, and nothing is written over.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::store::Machine;
use super::vault::There;
use crate::cli::output::Failure;
use crate::shared::kept_git::{BRANCH, KeptGit};

/// How it stands with a copy, as its record keeps it.
pub struct Copy {
    folder: PathBuf,
    /// When it was last the same as the vault there.
    at: Option<String>,
    head: Option<String>,
    /// The files that stopped it, changed or made here.
    files: Vec<String>,
    /// Another reason it stands still.
    why: Option<String>,
}

/// What Mesa keeps of the machine `name` for its vault. The name may be `..`, so it never stands alone.
pub(super) fn folder_of(name: &str) -> PathBuf {
    Path::new(&crate::profile::context::home())
        .join(".mesa/.machine-vaults")
        .join(format!("{name}.vault"))
}

/// `f` alone with the machine's folder, which is made.
pub(super) fn locked<R>(
    folder: &Path,
    f: impl FnOnce() -> Result<R, Failure>,
) -> Result<R, Failure> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(|e| Failure::internal(format!("cannot make {}: {e}", folder.display())))?;
    crate::shared::locked::with_file_lock(&folder.join("vault"), f)?
}

fn record(name: &str) -> PathBuf {
    folder_of(name).join("copy.json")
}

impl Copy {
    pub fn read(name: &str) -> Option<Copy> {
        let kept = crate::shared::state::read_object(&record(name));
        let text = |key: &str| Some(kept.get(key)?.as_str()?.to_owned());
        let files = kept.get("files").and_then(Value::as_array);
        Some(Copy {
            folder: text("folder")?.into(),
            at: text("at"),
            head: text("head"),
            files: files
                .into_iter()
                .flatten()
                .filter_map(|f| Some(f.as_str()?.to_owned()))
                .collect(),
            why: text("why"),
        })
    }

    pub fn json(&self) -> Value {
        json!({
            "folder": self.folder,
            "at": self.at,
            "head": self.head,
            "files": self.files,
            "why": self.why,
        })
    }

    pub fn words(&self) -> String {
        let folder = self.folder.display();
        if let Some(why) = &self.why {
            return why.clone();
        }
        if self.files.is_empty() {
            return format!("{folder} is in step");
        }
        format!(
            "{folder} is for reading, and was changed here, so it stands still and nothing is written over:\n{}\nMove what you want to keep somewhere else. Mesa then brings the machine's note back.",
            self.files.join("\n")
        )
    }
}

/// Brings the copy of `machine`'s vault in step, or says in it why it stands still. A machine that is not
/// reached is a failure and changes nothing of it.
pub fn sync(machine: &Machine) -> Result<Copy, Failure> {
    let there = There::ask(machine)?;
    if there.vault.is_none() {
        let message = format!("{} has no vault yet", machine.name);
        return Err(Failure::usage(message));
    }
    locked(&folder_of(&machine.name), || {
        let mut copy = Copy::read(&machine.name).unwrap_or_else(|| Copy {
            folder: super::vault::copies().join(format!("{} (copy for reading)", machine.name)),
            at: None,
            head: None,
            files: Vec::new(),
            why: None,
        });
        follow(machine, &there, &mut copy)?;
        let kept = crate::shared::state::change_json(&record(&machine.name), |_| {
            crate::shared::state::Change::<(), ()>::Next(copy.json(), ())
        });
        kept.and_then(Result::ok)
            .ok_or_else(|| Failure::internal("the state of the copy could not be kept"))?;
        Ok(copy)
    })
}

fn follow(machine: &Machine, there: &There, copy: &mut Copy) -> Result<(), Failure> {
    let repository = folder_of(&machine.name).join("copy.git");
    let gone = !copy.folder.exists();
    if copy.at.is_none() && !gone && !empty(&copy.folder) {
        let message = format!(
            "{} is there already, and is not Mesa's",
            copy.folder.display()
        );
        return Err(Failure::usage(message));
    }
    std::fs::create_dir_all(&copy.folder)
        .map_err(|e| Failure::internal(format!("cannot make {}: {e}", copy.folder.display())))?;
    let open = || KeptGit::open(&repository, &copy.folder, Some(super::ssh::for_git()));
    let mut git = open()?;
    git.unlock();
    git.run(&[
        "fetch",
        "-q",
        "--no-tags",
        &there.address,
        &format!("+{BRANCH}:refs/there"),
    ])?;
    let new = git
        .commit("refs/there")
        .ok_or_else(|| Failure::internal(format!("{} sent no vault", machine.name)))?;
    let same_vault = |git: &KeptGit| {
        git.commit("HEAD").is_none()
            || git
                .run(&["merge-base", "--is-ancestor", "HEAD", "refs/there"])
                .is_ok()
    };
    if !same_vault(&git) {
        if !gone {
            copy.why = Some(format!(
                "The vault on {} is another one than before. Move {} somewhere else, and Mesa makes a new copy.",
                machine.name,
                copy.folder.display()
            ));
            return Ok(());
        }
        std::fs::remove_dir_all(&repository)
            .map_err(|e| Failure::internal(format!("cannot remove the old copy: {e}")))?;
        git = open()?;
        git.run(&[
            "fetch",
            "-q",
            "--no-tags",
            &there.address,
            &format!("+{BRANCH}:refs/there"),
        ])?;
    }
    copy.why = unfit(&git.run(&["ls-tree", "-r", "-z", "--name-only", "refs/there"])?);
    copy.files = Vec::new();
    if copy.why.is_some() {
        return Ok(());
    }
    if git.commit("HEAD").is_none() {
        git.run(&["read-tree", "-m", "-u", "refs/there"])?;
        git.run(&["update-ref", BRANCH, &new])?;
    } else {
        let (changed, missing) = touched(&git)?;
        if !changed.is_empty() {
            copy.files = changed;
            return Ok(());
        }
        for some in missing.chunks(200) {
            let mut words = vec!["checkout-index", "-q", "--"];
            words.extend(some.iter().map(String::as_str));
            git.run(&words)?;
        }
        // Refuses by itself what was changed since.
        git.run(&["merge", "-q", "--ff-only", "--no-verify", "refs/there"])?;
    }
    copy.head = Some(new);
    copy.at = Some(crate::shared::state::now_iso());
    Ok(())
}

fn empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut found| found.next().is_none())
}

/// The files changed or made in the copy, and those taken out of it. What an app keeps for itself
/// (Obsidian's settings, the Finder's) is neither.
fn touched(git: &KeptGit) -> Result<(Vec<String>, Vec<String>), Failure> {
    let (mut changed, mut missing) = (Vec::new(), Vec::new());
    let said = git.run(&[
        "status",
        "--porcelain",
        "-z",
        "--no-renames",
        "--untracked-files=all",
        "--ignored",
    ])?;
    for line in said.split('\0').filter(|line| line.len() > 3) {
        let (state, file) = line.split_at(3);
        if crate::vault::scope::is_internal(file) {
            continue;
        }
        match state {
            " D " => missing.push(file.to_owned()),
            _ => changed.push(file.to_owned()),
        }
    }
    Ok((changed, missing))
}

/// Why the machine's files cannot be laid out here: Obsidian runs what is in its folder, and two names
/// that differ by their capitals are one file on a Mac.
fn unfit(names: &str) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    for name in names.split('\0').filter(|name| !name.is_empty()) {
        if crate::vault::scope::is_internal(name) {
            return Some(format!("The machine sent {name}, which no copy takes."));
        }
        if !seen.insert(name.to_lowercase()) {
            return Some(format!(
                "Two notes on the machine differ only by capitals, which a Mac cannot keep: {name}. Rename one there."
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::unfit;

    #[test]
    fn a_plugin_and_two_names_a_mac_has_as_one_are_not_laid_out() {
        assert_eq!(unfit("wiki/tides.md\0log.md\0"), None);
        assert!(unfit("a/.Obsidian/plugins/x/main.js\0").is_some());
        assert!(unfit("wiki/Tides.md\0wiki/tides.md\0").is_some());
    }
}
