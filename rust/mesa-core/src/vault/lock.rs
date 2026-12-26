//! The vault's lock, `.mesa/lock`: every write of Mesa's to the vault holds it. Each way to take it
//! keeps the wait and the errors of the command it was written for.

use std::fs;
use std::path::Path;

use crate::cli::output::Failure;
use crate::shared::locked::unwritable;

/// `withVaultLock`: `f` holding `.mesa/lock`; a held lock is the original's to wait on.
pub(crate) fn under_lock<R>(vault: &Path, f: impl FnOnce() -> Option<R>) -> Option<R> {
    let mesa = vault.join(".mesa");
    fs::create_dir_all(&mesa).ok()?;
    crate::shared::state::locked_at(&mesa.join("lock"), f)?
}

/// `withVaultLock` as core waits on it (20 tries 250 ms apart), with its errors: the vault's
/// lockedBy, or the lock folder that cannot be made.
pub(crate) fn vault_lock<R>(
    vault: &Path,
    f: impl FnOnce() -> Result<R, Failure>,
) -> Result<R, Failure> {
    let mesa = vault.join(".mesa");
    let shown = mesa.display().to_string();
    // An fs error core rethrows: internal, in Node's words.
    let failed = |e: &std::io::Error, syscall: &str, path: &str| {
        Failure::internal(crate::shared::state::node_error(e, syscall, path))
    };
    fs::create_dir_all(&mesa).map_err(|e| failed(&e, "mkdir", &shown))?;
    let lock = mesa.join("lock");
    match crate::shared::state::waited(&lock, 20, 250, f) {
        Some(Ok(done)) => done,
        Some(Err(())) => Err(crate::shared::state::locked_by("the vault", &lock, "vault")),
        None => {
            let e = std::io::Error::from_raw_os_error(13);
            Err(failed(&e, "open", &lock.display().to_string()))
        }
    }
}

/// vault-lock.ts `withVaultLock`: `f` holding the vault's `.mesa/lock`, waited for as core
/// waits (250 pauses of 20 ms), else `lockedBy('the vault')`.
pub fn with_vault_lock<R>(vault: &Path, f: impl FnOnce() -> R) -> Result<R, Failure> {
    let mesa = vault.join(".mesa");
    std::fs::create_dir_all(&mesa).map_err(|e| {
        let shown = mesa.display().to_string();
        Failure::internal(crate::shared::state::node_error(&e, "mkdir", &shown))
    })?;
    let lock = mesa.join("lock");
    match crate::shared::state::waited(&lock, 250, 20, f) {
        Some(Ok(done)) => Ok(done),
        Some(Err(())) => Err(crate::shared::state::locked_by("the vault", &lock, "vault")),
        None => Err(unwritable(&lock, "open", &lock)),
    }
}
