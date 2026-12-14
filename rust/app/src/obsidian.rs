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

/// `obsidian manager` (`openVaultManager`): `open obsidian://choose-vault`.
pub fn manager(call: &Call) -> Option<ExitCode> {
    open_uri(call.json, "obsidian://choose-vault")
}

/// `openUri`: `open <uri>`, five seconds at most, and its failure as core words it. An `open` not
/// on PATH, or one that does not start or ends past the timeout, is `None`. shortcut: past the
/// timeout the original opens it a second time.
fn open_uri(json: bool, uri: &str) -> Option<ExitCode> {
    if !crate::which::on_path("open") {
        return None;
    }
    let opened = crate::process::run("open", &[uri], 5)?;
    if !opened.ok {
        // execFile's own message when the run printed nothing.
        let detail = opened
            .detail()
            .map_or_else(|| format!("Command failed: open {uri}"), str::to_owned);
        let message = format!("could not open {uri}: {detail}");
        return Some(crate::output::fail(json, "internal", &message));
    }
    said(json, "uri", uri)
}

/// What `vault open` and `obsidian manager` say once opened.
fn said(json: bool, method: &str, target: &str) -> Option<ExitCode> {
    let data = json!({"opened": true, "method": method, "target": target});
    let text = format!("opened {target} ({method})");
    Some(crate::output::say_data(json, &data, &text))
}

/// Obsidian's CLI when "Command line interface" is on in its settings.
const REGISTERED: &str = "/usr/local/bin/obsidian";

/// `vault open [note] [--cli]` (vault/obsidian.ts `openInObsidian`): the vault, or one item in it (a
/// note's `.md` may be left out), through its `obsidian://` URI, or the registered CLI for a note
/// with --cli; a vault that is not a folder, a note not there, one Obsidian's list does not know or
/// knows twice by name refused.
pub fn open(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let vault = config["vault"].as_str()?;
    if !Path::new(vault).is_dir() {
        let message = format!("vault {vault} does not exist; run mesa vault init");
        return Some(crate::output::fail(json, "invalid_config", &message));
    }
    // The exact item first, so a canvas, an attachment or a file with no extension opens as named.
    let is_file = |path: &str| -> Option<Result<bool, ExitCode>> {
        let (refused, at) = crate::vault_scope::out_of_scope(vault, path)?;
        if let Some(why) = refused {
            let message = format!("vault path {path} is {why}");
            return Some(Err(crate::output::usage_error(json, &message)));
        }
        Some(Ok(
            std::fs::metadata(Path::new(vault).join(at)).is_ok_and(|m| m.is_file())
        ))
    };
    let mut note = call.one("note").map(String::from);
    if let Some(given) = note.clone() {
        match is_file(&given)? {
            Err(code) => return Some(code),
            Ok(true) => {}
            Ok(false) => match is_file(&format!("{given}.md"))? {
                Err(code) => return Some(code),
                Ok(true) => note = Some(format!("{given}.md")),
                Ok(false) => {
                    let message = format!("no note at {given} in {vault}");
                    return Some(crate::output::fail(json, "not_found", &message));
                }
            },
        }
    }
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let list = Path::new(&home).join("Library/Application Support/obsidian/obsidian.json");
    let resolved = crate::opened::absolute(vault)?;
    let known = known(&list)?;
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
        .any(|p| Path::new(p).exists());
        let message = format!(
            "Obsidian does not know the vault {vault} yet: open it once with \"Open folder as vault\" in Obsidian, then retry"
        );
        let details = json!({"unknownVault": true, "vault": resolved, "installed": installed});
        return Some(crate::output::fail_with(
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
        return Some(crate::output::fail(json, "invalid_config", &message));
    }
    if call.values.given("cli")
        && let Some(note) = &note
        && Path::new(&crate::process::program(REGISTERED)).exists()
    {
        let args = [
            format!("vault={base}"),
            "open".into(),
            format!("path={note}"),
        ];
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if crate::process::run(REGISTERED, &args, 5)?.ok {
            return said(json, "cli", note);
        }
    }
    let encode = crate::http::encode_uri_component;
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
