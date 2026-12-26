//! `vault status` and `vault init` (vault/vault.ts `vaultStatus`, `initVault`; the CLI's
//! vault/layout.ts): the layout of ADR-0006 checked, or what of it is missing created, log.md first
//! (its line marks a Mesa vault), AGENTS.md from core's template, index.md, then the folders; an
//! existing file never overwritten, and a folder that is neither empty nor a vault refused unless
//! forced. Init keeps no receipt (its record has no kind). profile/init.rs lays out a new
//! profile's vault through `init`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// `LAYOUT`, in creation order: each name, and whether it is a file.
const LAYOUT: [(&str, bool); 8] = [
    ("log.md", true),
    ("AGENTS.md", true),
    ("index.md", true),
    ("raw", false),
    ("wiki", false),
    ("projects", false),
    ("receipts", false),
    ("daily", false),
];
/// The end of log.md's first line.
const MADE: &str = " vault initialised by mesa\n";
const TEMPLATE: &str = include_str!("../../../../packages/core/templates/vault-AGENTS.md");
const INDEX: &str =
    "# Index\n\nOne line per note in `wiki/` and `projects/`: a link and a summary.\n";

/// What of the layout is missing at `vault`, in creation order.
fn missing(vault: &Path) -> Vec<(&'static str, bool)> {
    let present = |(name, file): &(&str, bool)| {
        std::fs::metadata(vault.join(name))
            .is_ok_and(|m| if *file { m.is_file() } else { m.is_dir() })
    };
    LAYOUT.into_iter().filter(|i| !present(i)).collect()
}

/// Whether nothing is at `vault` but the layout as it was made: no one used that vault yet.
pub fn unused(vault: &Path) -> bool {
    let mut left = vec![vault.to_path_buf()];
    while let Some(folder) = left.pop() {
        let Ok(all) = std::fs::read_dir(&folder) else {
            return false;
        };
        for entry in all {
            let Ok(entry) = entry else { return false };
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => left.push(entry.path()),
                Ok(_)
                    if folder == vault
                        && as_made(vault).iter().any(|n| entry.file_name() == *n) => {}
                _ => return false,
            }
        }
    }
    true
}

/// The files of the layout that are at `vault` as they were made.
pub fn as_made(vault: &Path) -> Vec<&'static str> {
    let made = |name: &str| {
        std::fs::read_to_string(vault.join(name)).is_ok_and(|text| match name {
            "log.md" => text.lines().count() == 1 && text.ends_with(MADE),
            "AGENTS.md" => text == TEMPLATE,
            _ => text == INDEX,
        })
    };
    let files = LAYOUT.into_iter().filter(|(_, file)| *file);
    files
        .map(|(name, _)| name)
        .filter(|name| made(name))
        .collect()
}

/// `acceptsMesaWrites`: a path that is not there takes them too.
pub fn accepts(vault: &Path) -> Option<bool> {
    Some(!vault.exists() || crate::receipts::write::accepts_mesa_writes(vault)?)
}

/// `init` for callers that take an Option; always `Some`.
pub fn init(vault: &Path, force: bool) -> Option<Result<Vec<&'static str>, Failure>> {
    Some(initialised(vault, force))
}

/// `initVault`: the names it created, or core's invalid_config, or the error a write throws.
pub fn initialised(vault: &Path, force: bool) -> Result<Vec<&'static str>, Failure> {
    let path = &vault.display().to_string();
    let refuse = |message: String| Err(Failure::new("invalid_config", message));
    let mkdir = |dir: &Path| {
        std::fs::create_dir_all(dir).map_err(|e| {
            let shown = dir.display().to_string();
            Failure::internal(crate::shared::state::node_error(&e, "mkdir", &shown))
        })
    };
    if std::fs::metadata(vault).is_ok_and(|m| !m.is_dir()) {
        return refuse(format!("vault {path} is not a folder"));
    }
    let missing = missing(vault);
    if let Some((name, file)) = missing.iter().find(|(n, _)| vault.join(n).exists()) {
        let kind = if *file { "file" } else { "folder" };
        return refuse(format!(
            "{} exists but is not a {kind}",
            vault.join(name).display()
        ));
    }
    // A log.md that does not read marks no vault.
    if !missing.is_empty() && !force && !accepts(vault).unwrap_or(false) {
        return refuse(format!(
            "{path} is not empty and is not a vault; set another vault path with mesa config set vault <path>, or rerun with --force"
        ));
    }
    mkdir(vault)?;
    let now = crate::shared::state::now_iso();
    let mut created = Vec::new();
    for (name, file) in missing {
        let target = vault.join(name);
        let made = if file {
            let text = match name {
                "log.md" => format!("- {now}{MADE}"),
                "AGENTS.md" => TEMPLATE.to_owned(),
                _ => INDEX.to_owned(),
            };
            crate::shared::state::create_atomic(&target, text.as_bytes(), 0o666).ok_or_else(
                || {
                    // createFileAtomic's temp file: the folder's own error, else permission denied.
                    let e = std::fs::metadata(vault)
                        .err()
                        .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
                    let shown = target.display().to_string();
                    Failure::internal(crate::shared::state::node_error(&e, "open", &shown))
                },
            )?
        } else {
            mkdir(&target)?;
            true
        };
        if made {
            created.push(name);
        }
    }
    Ok(created)
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let path = config["vault"].as_str().unwrap_or_default();
    let vault = Path::new(path);
    if call.name == "vault status" {
        let names: Vec<&str> = missing(vault).iter().map(|(n, _)| *n).collect();
        let ok = names.is_empty();
        let text = if ok {
            format!("vault ok: {path}")
        } else {
            format!("vault {path} is missing: {}", names.join(", "))
        };
        let data = json!({"path": path, "ok": ok, "missing": names});
        let _ = say_data(call.json, &data, &text);
        return Some(ExitCode::from(if ok { 0 } else { 3 }));
    }
    let created = match initialised(vault, call.values.given("force")) {
        Ok(created) => created,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let text = if created.is_empty() {
        "vault already initialised".to_owned()
    } else {
        format!("created {} in {path}", created.join(", "))
    };
    let data = json!({"path": path, "created": created, "receipt": null});
    Some(say_data(call.json, &data, &text))
}
