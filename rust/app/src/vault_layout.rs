//! `vault status` and `vault init` (vault/vault.ts `vaultStatus`, `initVault`; the CLI's
//! vault/layout.ts): the layout of ADR-0006 checked, or what of it is missing created, log.md first;
//! an existing file never overwritten, and a folder that is neither empty nor a vault refused
//! unless forced. Init keeps no receipt (its record has no kind).

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::{fail, say_data};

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
const TEMPLATE: &str = include_str!("../../../packages/core/templates/vault-AGENTS.md");
const INDEX: &str =
    "# Index\n\nOne line per note in `wiki/` and `projects/`: a link and a summary.\n";

pub fn answer(call: &Call) -> Option<ExitCode> {
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let path = config["vault"].as_str()?;
    let vault = Path::new(path);
    let present = |(name, file): &(&str, bool)| {
        std::fs::metadata(vault.join(name))
            .is_ok_and(|m| if *file { m.is_file() } else { m.is_dir() })
    };
    let missing: Vec<&(&str, bool)> = LAYOUT.iter().filter(|i| !present(i)).collect();
    let names: Vec<&str> = missing.iter().map(|(n, _)| *n).collect();
    if call.name == "vault status" {
        let ok = missing.is_empty();
        let text = if ok {
            format!("vault ok: {path}")
        } else {
            format!("vault {path} is missing: {}", names.join(", "))
        };
        let data = json!({"path": path, "ok": ok, "missing": names});
        let _ = say_data(call.json, &data, &text);
        return Some(ExitCode::from(if ok { 0 } else { 3 }));
    }
    let json = call.json;
    let refuse = |message: String| Some(fail(json, "invalid_config", &message));
    if std::fs::metadata(vault).is_ok_and(|m| !m.is_dir()) {
        return refuse(format!("vault {path} is not a folder"));
    }
    if let Some((name, file)) = missing.iter().find(|(n, _)| vault.join(n).exists()) {
        let kind = if *file { "file" } else { "folder" };
        return refuse(format!(
            "{} exists but is not a {kind}",
            vault.join(name).display()
        ));
    }
    let accepts = !vault.exists() || crate::receipt_write::accepts_mesa_writes(vault)?;
    if !missing.is_empty() && !call.values.given("force") && !accepts {
        return refuse(format!(
            "{path} is not empty and is not a vault; set another vault path with mesa config set vault <path>, or rerun with --force"
        ));
    }
    std::fs::create_dir_all(vault).ok()?;
    let now = crate::state::iso(crate::state::now_ms());
    let mut created = Vec::new();
    for (name, file) in missing {
        let target = vault.join(name);
        let made = if *file {
            let text = match *name {
                "log.md" => format!("- {now} {}\n", "vault initialised by mesa"),
                "AGENTS.md" => TEMPLATE.to_owned(),
                _ => INDEX.to_owned(),
            };
            create_new(&target, &text)?
        } else {
            std::fs::create_dir_all(&target).ok()?;
            true
        };
        if made {
            created.push(*name);
        }
    }
    let text = if created.is_empty() {
        "vault already initialised".to_owned()
    } else {
        format!("created {} in {path}", created.join(", "))
    };
    let data = json!({"path": path, "created": created, "receipt": null});
    Some(say_data(json, &data, &text))
}

/// `createFileAtomic`: the file written whole, unless one is there already (`false`).
fn create_new(target: &Path, text: &str) -> Option<bool> {
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
    {
        Ok(mut file) => {
            file.write_all(text.as_bytes()).ok()?;
            file.sync_all().ok()?;
            Some(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Some(false),
        Err(_) => None,
    }
}
