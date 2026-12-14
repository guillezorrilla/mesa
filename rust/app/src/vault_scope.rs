//! The vault's scope as vault/scope.ts holds it: its internals, and the folder a read needs.

use std::process::ExitCode;

/// vault/layout.ts `INTERNALS`, lowercase.
const INTERNALS: [&str; 5] = [".obsidian", ".mesa", ".trash", ".git", ".ds_store"];

/// `isInternal`: whether a vault-relative path is, or lies in, a vault internal, in any folder.
pub fn is_internal(path: &str) -> bool {
    path.split('/')
        .any(|p| INTERNALS.contains(&p.to_lowercase().as_str()))
}

/// `requireVaultFolder`: a configured vault must exist as a folder before a read.
pub fn require_folder(json: bool, vault: &str) -> Result<(), ExitCode> {
    folder_failure(vault).map_err(|f| f.answer(json))
}

/// `require_folder`'s refusal, for the caller to say.
pub fn folder_failure(vault: &str) -> Result<(), crate::output::Failure> {
    use crate::output::Failure;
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
