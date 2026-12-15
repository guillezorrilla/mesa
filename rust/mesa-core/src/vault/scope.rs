//! The vault's scope as vault/scope.ts holds it: its internals, and the folder a read needs.

use std::process::ExitCode;

/// vault/layout.ts `INTERNALS`, lowercase.
const INTERNALS: [&str; 5] = [".obsidian", ".mesa", ".trash", ".git", ".ds_store"];

/// `isInternal`: whether a vault-relative path is, or lies in, a vault internal, in any folder.
pub fn is_internal(path: &str) -> bool {
    path.split('/')
        .any(|p| INTERNALS.contains(&p.to_lowercase().as_str()))
}

/// `outOfScope`: why the vault-relative `path` is out of the vault's scope, `Ok(None)` when it is
/// in, with `resolve`d path (vault-relative, its `.` and empty parts folded) beside it. The real
/// target is followed through any link to the nearest part that exists. `None` for a vault that is
/// not an absolute path, or one that is a broken link (core throws there).
pub fn out_of_scope(vault: &str, path: &str) -> Option<(Option<&'static str>, String)> {
    if !vault.starts_with('/') {
        return None;
    }
    let parts: Vec<&str> = path.split('/').collect();
    let at: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let at = at.join("/");
    let refused = |why| Some((Some(why), at.clone()));
    if path.starts_with('/') || parts.contains(&"..") || at.is_empty() {
        return refused("outside the vault");
    }
    if is_internal(path) {
        return refused("a vault internal");
    }
    let root = std::path::Path::new(vault);
    let present = |p: &std::path::Path| std::fs::symlink_metadata(p).is_ok();
    if !present(root) {
        return Some((None, at));
    }
    // realFile: the nearest part that exists made real, the rest kept as written.
    let file = root.join(&at);
    let mut existing = file.as_path();
    while !present(existing) {
        existing = existing.parent()?;
    }
    let Ok(real) = std::fs::canonicalize(existing) else {
        return refused("a broken link");
    };
    let real = real.join(file.strip_prefix(existing).ok()?);
    let real_root = std::fs::canonicalize(root).ok()?;
    let Ok(inside) = real.strip_prefix(&real_root) else {
        return refused("outside the vault");
    };
    if is_internal(inside.to_str()?) {
        return refused("a vault internal");
    }
    Some((None, at))
}

/// `requireVaultFolder`: a configured vault must exist as a folder before a read.
pub fn require_folder(json: bool, vault: &str) -> Result<(), ExitCode> {
    folder_failure(vault).map_err(|f| f.answer(json))
}

/// `require_folder`'s refusal, for the caller to say.
pub fn folder_failure(vault: &str) -> Result<(), crate::cli::output::Failure> {
    use crate::cli::output::Failure;
    match std::fs::metadata(vault) {
        Err(_) => {
            let message = format!("vault {vault} does not exist; run mesa vault init");
            Err(Failure::new("not_found", message))
        }
        Ok(meta) if !meta.is_dir() => Err(Failure::new(
            "invalid_config",
            format!("vault {vault} is not a folder"),
        )),
        Ok(_) => Ok(()),
    }
}
