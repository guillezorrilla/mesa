//! `mesa obsidian vaults`: `vaultChoices` in core's vault/obsidian.ts. Obsidian's own vault list,
//! most recently opened first, the folders that still exist, and a new folder to suggest.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let home = crate::profile::context::home();
    let list = Path::new(&home).join("Library/Application Support/obsidian/obsidian.json");
    let vaults: Vec<Value> = known(&list)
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
    Some(crate::cli::output::say_data(
        call.json,
        &data,
        &lines.join("\n"),
    ))
}

/// `knownVaults`: the list's folders, newest `ts` first (one with none, or not a number, as 0);
/// a missing or unreadable list, or a path that is not a string (resolve throws), is none.
pub(crate) fn known(list: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(list) else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let Some(Value::Object(vaults)) = parsed.get("vaults") else {
        return Vec::new();
    };
    let mut rows: Vec<(f64, String)> = Vec::new();
    for v in vaults.values() {
        let ts = v["ts"].as_f64().unwrap_or(0.0);
        match &v["path"] {
            Value::String(p) if !p.is_empty() => {
                rows.push((
                    ts,
                    crate::sessions::record::opened::absolute(p).unwrap_or_else(|| p.clone()),
                ));
            }
            p if crate::shared::formats::js_json::truthy(p) => return Vec::new(),
            _ => {}
        }
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    rows.into_iter().map(|(_, p)| p).collect()
}

/// `obsidian manager` (`openVaultManager`): `open obsidian://choose-vault`.
pub fn manager(call: &Call) -> Option<ExitCode> {
    if let Err(refused) = crate::shared::system::needs_mac("opening Obsidian") {
        return Some(refused.answer(call.json));
    }
    open_uri(call.json, "obsidian://choose-vault")
}

/// `openUri`: `open <uri>`, five seconds at most, and its failure as core words it.
fn open_uri(json: bool, uri: &str) -> Option<ExitCode> {
    let fail = |detail: &str| {
        let message = format!("could not open {uri}: {detail}");
        Some(crate::cli::output::fail(json, "internal", &message))
    };
    if !crate::shared::programs::which::on_path("open") {
        return fail("spawn open ENOENT");
    }
    let Some(opened) = crate::shared::process::run("open", &[uri], 5) else {
        return fail("open did not finish within 5 s");
    };
    if !opened.ok {
        // execFile's own message when the run printed nothing.
        let detail = opened
            .detail()
            .map_or_else(|| format!("Command failed: open {uri}"), str::to_owned);
        let message = format!("could not open {uri}: {detail}");
        return Some(crate::cli::output::fail(json, "internal", &message));
    }
    said(json, "uri", uri)
}

/// What `vault open` and `obsidian manager` say once opened.
fn said(json: bool, method: &str, target: &str) -> Option<ExitCode> {
    let data = json!({"opened": true, "method": method, "target": target});
    let text = format!("opened {target} ({method})");
    Some(crate::cli::output::say_data(json, &data, &text))
}

/// Obsidian's CLI when "Command line interface" is on in its settings.
const REGISTERED: &str = "/usr/local/bin/obsidian";

/// `vault open [note] [--cli]` (vault/obsidian.ts `openInObsidian`): the vault, or one item in it (a
/// note's `.md` may be left out), through its `obsidian://` URI, or the registered CLI for a note
/// with --cli; a vault that is not a folder, a note not there, one Obsidian's list does not know or
/// knows twice by name refused.
pub fn open(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    if let Err(refused) = crate::shared::system::needs_mac("opening the vault in Obsidian") {
        return Some(refused.answer(json));
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // ConfigSchema requires the vault's path.
    let vault = config["vault"].as_str().unwrap_or_default();
    if !Path::new(vault).is_dir() {
        let message = format!("vault {vault} does not exist; run mesa vault init");
        return Some(crate::cli::output::fail(json, "invalid_config", &message));
    }
    open_in(call, vault)
}

/// `open` of the call's note in the folder `vault`, which is there.
pub(crate) fn open_in(call: &Call, vault: &str) -> Option<ExitCode> {
    let json = call.json;
    // The exact item first, so a canvas, an attachment or a file with no extension opens as named.
    // A vault that is a broken link (out_of_scope's None) holds no file.
    let is_file = |path: &str| -> Result<bool, ExitCode> {
        let Some((refused, at)) = crate::vault::scope::out_of_scope(vault, path) else {
            return Ok(false);
        };
        if let Some(why) = refused {
            let message = format!("vault path {path} is {why}");
            return Err(crate::cli::output::usage_error(json, &message));
        }
        Ok(std::fs::metadata(Path::new(vault).join(at)).is_ok_and(|m| m.is_file()))
    };
    let mut note = call.one("note").map(String::from);
    if let Some(given) = note.clone() {
        match is_file(&given) {
            Err(code) => return Some(code),
            Ok(true) => {}
            Ok(false) => match is_file(&format!("{given}.md")) {
                Err(code) => return Some(code),
                Ok(true) => note = Some(format!("{given}.md")),
                Ok(false) => {
                    let message = format!("no note at {given} in {vault}");
                    return Some(crate::cli::output::fail(json, "not_found", &message));
                }
            },
        }
    }
    let list = Path::new(&crate::profile::context::home())
        .join("Library/Application Support/obsidian/obsidian.json");
    let resolved =
        crate::sessions::record::opened::absolute(vault).unwrap_or_else(|| vault.to_owned());
    let known = known(&list);
    let name_of = |p: &str| {
        Path::new(p)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    };
    if !known.contains(&resolved) {
        let installed = [
            REGISTERED,
            "/Applications/Obsidian.app/Contents/MacOS/obsidian-cli",
        ]
        .iter()
        .any(|p| Path::new(&crate::shared::process::program(p)).exists());
        let message = format!(
            "Obsidian does not know the vault {vault} yet: open it once with \"Open folder as vault\" in Obsidian, then retry"
        );
        let details = json!({"unknownVault": true, "vault": resolved, "installed": installed});
        return Some(crate::cli::output::fail_with(
            json,
            "not_found",
            &message,
            Some(details),
        ));
    }
    let base = name_of(vault).unwrap_or_default();
    let namesakes: Vec<&String> = known
        .iter()
        .filter(|p| name_of(p).as_deref() == Some(base.as_str()))
        .collect();
    if namesakes.len() > 1 {
        let all: Vec<&str> = namesakes.iter().map(|s| s.as_str()).collect();
        let message = format!(
            "Obsidian knows {} vaults named {base} ({}); rename one folder so the name is unique",
            namesakes.len(),
            all.join(", ")
        );
        return Some(crate::cli::output::fail(json, "invalid_config", &message));
    }
    if call.values.given("cli")
        && let Some(note) = &note
        && Path::new(&crate::shared::process::program(REGISTERED)).exists()
    {
        let args = [
            format!("vault={base}"),
            "open".into(),
            format!("path={note}"),
        ];
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        // A CLI that fails (the app closed) falls back to the URI.
        if crate::shared::process::run(REGISTERED, &args, 5).is_some_and(|ran| ran.ok) {
            return said(json, "cli", note);
        }
    }
    let encode = crate::shared::net::http::encode_uri_component;
    let uri = match &note {
        None => format!("obsidian://open?vault={}", encode(&base)),
        Some(note) => format!(
            "obsidian://open?vault={}&file={}",
            encode(&base),
            encode(note)
        ),
    };
    open_uri(json, &uri)
}
