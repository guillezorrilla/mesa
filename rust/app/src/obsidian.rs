//! `mesa obsidian vaults`: `vaultChoices` in core's vault/obsidian.ts. Obsidian's own vault list,
//! most recently opened first, the folders that still exist, and a new folder to suggest.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let list = Path::new(&home).join("Library/Application Support/obsidian/obsidian.json");
    let vaults: Vec<Value> = known(&list)?
        .into_iter()
        .filter(|path| Path::new(path).exists())
        .map(|path| {
            let name = Path::new(&path)
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            json!({"path": path, "name": name})
        })
        .collect();
    let suggested = format!("{home}/Documents/Mesa");
    let mut lines: Vec<String> = vaults
        .iter()
        .map(|v| v["path"].as_str().unwrap_or_default().to_owned())
        .collect();
    lines.push(format!("suggested {suggested}"));
    let data = json!({"vaults": vaults, "suggested": suggested});
    Some(crate::output::say_data(call.json, &data, &lines.join("\n")))
}

/// `knownVaults`: the list's folders, newest `ts` first; a missing or unreadable list is none.
/// A shape whose reading in JavaScript this does not copy (an index-like key, a `ts` that is not a
/// number, an entry that is not an object or a path that is not a string) is `None`.
pub(crate) fn known(list: &Path) -> Option<Vec<String>> {
    let Ok(text) = std::fs::read_to_string(list) else {
        return Some(Vec::new());
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&text) else {
        return Some(Vec::new());
    };
    let vaults = match parsed.get("vaults") {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(Value::Object(vaults)) => vaults,
        Some(_) => return None,
    };
    let mut rows: Vec<(f64, Option<String>)> = Vec::new();
    for (key, v) in vaults {
        if key.parse::<u32>().is_ok_and(|n| n.to_string() == *key) {
            return None;
        }
        let Value::Object(v) = v else { return None };
        let ts = match v.get("ts") {
            None | Some(Value::Null) => 0.0,
            Some(Value::Number(n)) => n.as_f64()?,
            Some(_) => return None,
        };
        let path = match v.get("path") {
            None | Some(Value::Null) => None,
            Some(Value::String(p)) if p.is_empty() => None,
            Some(Value::String(p)) => Some(crate::opened::absolute(p)?),
            Some(Value::Bool(false)) => None,
            Some(_) => return None,
        };
        rows.push((ts, path));
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    Some(rows.into_iter().filter_map(|(_, p)| p).collect())
}

/// `obsidian manager` (`openVaultManager`): `open obsidian://choose-vault`, five seconds at most,
/// and its failure as core words it. An `open` not on PATH, or one that does not start or ends
/// past the timeout, is `None`. shortcut: past the timeout the original opens it a second time.
pub fn manager(call: &Call) -> Option<ExitCode> {
    const URI: &str = "obsidian://choose-vault";
    if !crate::which::on_path("open") {
        return None;
    }
    let opened = crate::process::run("open", &[URI], 5)?;
    if !opened.ok {
        // execFile's own message when the run printed nothing.
        let detail = opened
            .detail()
            .map_or_else(|| format!("Command failed: open {URI}"), str::to_owned);
        let message = format!("could not open {URI}: {detail}");
        return Some(crate::output::fail(call.json, "internal", &message));
    }
    let data = json!({"opened": true, "method": "uri", "target": URI});
    Some(crate::output::say_data(
        call.json,
        &data,
        &format!("opened {URI}"),
    ))
}

/// `vault open` with no note (vault/obsidian.ts `openInObsidian`), up to its refusals: a vault
/// that is not a folder, or one Obsidian's list does not know. Opening one goes to the original.
pub fn open(call: &Call) -> Option<ExitCode> {
    if call.one("note").is_some() {
        return None;
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let vault = config["vault"].as_str()?;
    if !Path::new(vault).is_dir() {
        let message = format!("vault {vault} does not exist; run mesa vault init");
        return Some(crate::output::fail(call.json, "invalid_config", &message));
    }
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let list = Path::new(&home).join("Library/Application Support/obsidian/obsidian.json");
    let resolved = crate::opened::absolute(vault)?;
    if known(&list)?.contains(&resolved) {
        return None;
    }
    let installed = [
        "/usr/local/bin/obsidian",
        "/Applications/Obsidian.app/Contents/MacOS/obsidian-cli",
    ]
    .iter()
    .any(|p| Path::new(p).exists());
    let message = format!(
        "Obsidian does not know the vault {vault} yet: open it once with \"Open folder as vault\" in Obsidian, then retry"
    );
    let details = json!({"unknownVault": true, "vault": resolved, "installed": installed});
    Some(crate::output::fail_with(
        call.json,
        "not_found",
        &message,
        Some(details),
    ))
}
