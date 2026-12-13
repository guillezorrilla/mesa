//! vault/vault.ts `initVault` and the layout it creates (ADR-0006): log.md first (its line marks a
//! Mesa vault), AGENTS.md from core's template, index.md, then the folders. A file that is there
//! is never overwritten.

use std::path::Path;

use crate::output::Failure;

pub const VAULT_FILES: [&str; 3] = ["log.md", "AGENTS.md", "index.md"];
pub const VAULT_FOLDERS: [&str; 5] = ["raw", "wiki", "projects", "receipts", "daily"];

const AGENTS: &str = include_str!("../../../packages/core/templates/vault-AGENTS.md");
const INDEX: &str =
    "# Index\n\nOne line per note in `wiki/` and `projects/`: a link and a summary.\n";

/// `acceptsMesaWrites`: a missing folder takes them too; `None` where only the original judges.
pub fn accepts(path: &Path) -> Option<bool> {
    if std::fs::symlink_metadata(path).is_err() && !path.exists() {
        return Some(true);
    }
    crate::receipt_write::accepts_mesa_writes(path)
}

/// What of the layout is missing, files then folders, in creation order.
fn missing(path: &Path) -> Vec<(&'static str, bool)> {
    let files = VAULT_FILES.iter().map(|f| (*f, true));
    let folders = VAULT_FOLDERS.iter().map(|f| (*f, false));
    files
        .chain(folders)
        .filter(|(name, file)| {
            let at = path.join(name);
            if *file { !at.is_file() } else { !at.is_dir() }
        })
        .collect()
}

/// `initVault` without `force`: the names it created, or core's invalid_config. `None` when a
/// write fails as no Rust error can word it.
pub fn init(path: &Path) -> Option<Result<Vec<String>, Failure>> {
    let shown = path.to_str()?;
    if path.exists() && !path.is_dir() {
        let message = format!("vault {shown} is not a folder");
        return Some(Err(Failure::new("invalid_config", message)));
    }
    let missing = missing(path);
    if let Some((name, file)) = missing.iter().find(|(name, _)| path.join(name).exists()) {
        let kind = if *file { "file" } else { "folder" };
        let message = format!("{}/{name} exists but is not a {kind}", shown);
        return Some(Err(Failure::new("invalid_config", message)));
    }
    if !missing.is_empty() && !accepts(path)? {
        let message = format!(
            "{shown} is not empty and is not a vault; set another vault path with mesa config set vault <path>, or rerun with --force"
        );
        return Some(Err(Failure::new("invalid_config", message)));
    }
    std::fs::create_dir_all(path).ok()?;
    let now = crate::state::now_iso();
    let mut created = Vec::new();
    for (name, file) in missing {
        let target = path.join(name);
        let made = if file {
            let text = match name {
                "log.md" => format!("- {now} vault initialised by mesa\n"),
                "AGENTS.md" => AGENTS.to_owned(),
                _ => INDEX.to_owned(),
            };
            crate::state::create_atomic(&target, text.as_bytes(), 0o666)?
        } else {
            std::fs::create_dir_all(&target).ok()?;
            true
        };
        if made {
            created.push(name.to_owned());
        }
    }
    Some(Ok(created))
}
