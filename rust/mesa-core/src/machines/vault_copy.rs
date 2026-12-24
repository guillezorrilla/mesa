//! The copy of a machine's vault on this Mac, for reading. It only ever follows the machine: a file
//! that was changed here stops it, and nothing is written over.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::store::Machine;
use super::vault::There;
use crate::cli::output::Failure;
use crate::vault::kept_git::{BRANCH, KeptGit};

/// How it stands with a copy, as its record keeps it.
pub struct Copy {
    pub folder: PathBuf,
    /// When it was last the same as the vault there.
    pub at: Option<String>,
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

    /// Whether it waits for the person: it was changed here, or cannot go on.
    pub fn stopped(&self) -> bool {
        self.why.is_some() || !self.files.is_empty()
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
        let known = Copy::read(&machine.name);
        let ours = known.is_some();
        let mut copy = known.unwrap_or_else(|| Copy {
            folder: super::vault::copies().join(format!("{} (copy for reading)", machine.name)),
            at: None,
            head: None,
            files: Vec::new(),
            why: None,
        });
        follow(machine, &there, &mut copy, ours)?;
        keep(machine, &copy)?;
        Ok(copy)
    })
}

fn keep(machine: &Machine, copy: &Copy) -> Result<(), Failure> {
    crate::shared::state::change_json(&record(&machine.name), |_| {
        crate::shared::state::Change::<(), ()>::Next(copy.json(), ())
    })
    .and_then(Result::ok)
    .ok_or_else(|| Failure::internal("the state of the copy could not be kept"))
}

/// The commit of the machine's that was laid out last.
const LAID: &str = "refs/laid";

/// `ours` is a folder Mesa made before.
fn follow(machine: &Machine, there: &There, copy: &mut Copy, ours: bool) -> Result<(), Failure> {
    let repository = folder_of(&machine.name).join("copy.git");
    let gone = !copy.folder.exists() || empty(&copy.folder);
    if !ours && !gone {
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
        git.commit(LAID).is_none()
            || git
                .run(&["merge-base", "--is-ancestor", LAID, "refs/there"])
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
    copy.why = None;
    copy.files = Vec::new();
    // Kept before any file is, so a run that is cut off is gone on with.
    keep(machine, copy)?;
    match crate::vault::laid_out::lay_out(&git, "refs/there") {
        Err(why) => copy.why = Some(why),
        Ok(changed) if !changed.is_empty() => copy.files = changed,
        Ok(_) => {
            git.run(&["update-ref", LAID, &new])?;
            copy.head = Some(new);
            copy.at = Some(crate::shared::state::now_iso());
        }
    }
    Ok(())
}

fn empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut found| found.next().is_none())
}
