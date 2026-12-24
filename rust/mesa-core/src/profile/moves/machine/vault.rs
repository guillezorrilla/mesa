//! The vault in a move to a machine: it goes whole, the way `mesa machines vault send` copies it, and is
//! noted here note by note, so taking the move back leaves what changed there.

use std::path::{Path, PathBuf};

use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::side::Side;

/// The unit that is the vault.
pub(super) const UNIT: &str = "vault:notes";

/// Every note and file of the vault of `from` that the copy takes: Mesa's and Obsidian's own folders
/// stay, and so does a repository inside it.
pub(super) fn unit(from: &Side) -> Result<Unit, Failure> {
    let mut unit = Unit::new("vault", "notes", "Vault");
    let mut left = vec![String::new()];
    while let Some(folder) = left.pop() {
        for entry in std::fs::read_dir(from.vault.join(&folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let rel = format!("{folder}{name}");
            if crate::vault::scope::is_internal(&rel) {
                continue;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if !entry.path().join(".git").exists() {
                        left.push(format!("{rel}/"));
                    }
                }
                Ok(kind) if kind.is_file() => unit.file(from, Shelf::Vault(rel), None)?,
                _ => {}
            }
        }
    }
    Ok(unit)
}

/// After its notes were removed on the machine: the profile there keeps an empty vault, and with
/// `all` gone the history they came in goes too.
pub(super) fn emptied(side: &Side, all: bool) -> Result<(), Failure> {
    if all {
        let history: PathBuf = Path::new(&side.root).join(crate::vault::history::REPOSITORY);
        if history.exists() {
            std::fs::remove_dir_all(&history).map_err(|e| {
                Failure::internal(format!("cannot remove {}: {e}", history.display()))
            })?;
        }
    }
    // Forced, as the folders that are left may no longer read as a vault.
    crate::vault::layout::initialised(&side.vault, true).map(drop)
}
