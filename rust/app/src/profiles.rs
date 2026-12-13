//! profile/profiles.ts `profilesService`: `profile list` (every initialised profile under ~/.mesa,
//! by name, with its vault, projects, live windows, last use, and whether it is this one or the
//! app's), and `profile use|open|remove`.

use std::path::Path;
use std::process::ExitCode;
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let dir = Path::new(&home).join(".mesa");
    let current = crate::profile::name(call)?;
    // appProfile: the file's text trimmed, when there is one.
    let app_file = dir.join(".app-profile");
    let app = if app_file.exists() {
        crate::schema::js_trim(&String::from_utf8(std::fs::read(&app_file).ok()?).ok()?).to_string()
    } else {
        "default".to_string()
    };
    let mut rows = Vec::new();
    for name in names(&home)? {
        let paths = paths(&home, &name)?;
        let file = |key: &str| paths[key].as_str().map(Path::new);
        let vault = match crate::config::load(file("config")?)? {
            Some(config) => config["vault"].clone(),
            None => Value::Null,
        };
        let projects = crate::projects::registry(file("registry")?)?.len();
        let changed = ["sessions", "config"]
            .iter()
            .map(|key| {
                let meta = std::fs::metadata(file(key)?).ok()?;
                Some(
                    meta.modified()
                        .ok()?
                        .duration_since(UNIX_EPOCH)
                        .ok()?
                        .as_millis() as i64,
                )
            })
            .map(|ms| ms.unwrap_or(0))
            .max()?;
        rows.push(json!({
            "name": name,
            "dir": paths["root"],
            "vault": vault,
            "projects": projects,
            "liveSessions": live_sessions(&name)?,
            "lastUsed": crate::state::iso(changed),
            "current": name == current,
            "app": name == app,
        }));
    }
    let text = rows
        .iter()
        .map(|row| {
            let mut cells = vec![
                format!(
                    "{} {}",
                    if row["current"] == true { '*' } else { ' ' },
                    row["name"].as_str().unwrap_or_default()
                ),
                row["vault"]
                    .as_str()
                    .unwrap_or("(config does not read)")
                    .to_string(),
                format!("{} projects", row["projects"]),
                format!("{} live", row["liveSessions"]),
            ];
            if row["app"] == true {
                cells.push("opens in the app".to_string());
            }
            cells.join("  ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(say_data(call.json, &Value::Array(rows), &text))
}

/// `names`: the initialised profiles, sorted.
fn names(home: &str) -> Option<Vec<String>> {
    let dir = Path::new(home).join(".mesa");
    let mut names = Vec::new();
    if dir.exists() {
        for entry in std::fs::read_dir(&dir).ok()? {
            let name = entry.ok()?.file_name().into_string().ok()?;
            if valid(&name) && Path::new(paths(home, &name)?["config"].as_str()?).exists() {
                names.push(name);
            }
        }
    }
    names.sort();
    Some(names)
}

/// `PROFILE_NAME`: 1 to 64 letters, digits, - or _.
pub fn valid(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `existing`: an initialised profile's paths; `profileName`'s usage error, or not_found.
fn existing(json: bool, home: &str, name: &str) -> Option<Result<Value, ExitCode>> {
    if !valid(name) {
        let quoted = serde_json::to_string(name).ok()?;
        let message =
            format!("{quoted} is not a profile name: use 1 to 64 letters, digits, - or _");
        return Some(Err(usage_error(json, &message)));
    }
    let paths = paths(home, name)?;
    if !Path::new(paths["config"].as_str()?).exists() {
        return Some(Err(fail(json, "not_found", &format!("no profile {name}"))));
    }
    Some(Ok(paths))
}

/// `vaultOf`: the config's vault, null when it does not read.
fn vault_of(paths: &Value) -> Option<Value> {
    Some(
        match crate::config::read(Path::new(paths["config"].as_str()?))? {
            Ok(Some(config)) => config["vault"].clone(),
            _ => Value::Null,
        },
    )
}

/// `profile use|open|remove`.
pub fn admin(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let name = call.one("name")?;
    let app_file = Path::new(&home).join(".mesa/.app-profile");
    let app_profile = || -> Option<Option<String>> {
        if !app_file.exists() {
            return Some(None);
        }
        let text = String::from_utf8(std::fs::read(&app_file).ok()?).ok()?;
        Some(Some(crate::schema::js_trim(&text).to_string()))
    };
    if call.name == "profile remove" && !call.values.given("yes") {
        // The CLI's terminal confirm, before core runs; checks.rs refuses without a terminal.
        let vault = if call.values.given("delete-vault") {
            "and DELETES its vault"
        } else {
            "and keeps its vault"
        };
        let question = format!(
            "Remove profile {name}? This stops its sessions' server, forgets its projects and keys, {vault}."
        );
        if !crate::guardrail_gate::confirm(&question) {
            return Some(usage_error(json, "nothing was removed"));
        }
    }
    let paths = match existing(json, &home, name)? {
        Ok(paths) => paths,
        Err(code) => return Some(code),
    };
    let root = paths["root"].as_str()?;
    match call.name.as_str() {
        "profile use" => {
            crate::state::write_atomic(&app_file, format!("{name}\n").as_bytes(), 0o600)?;
            let text = format!("the app opens profile {name}");
            Some(say_data(json, &json!({"profile": name}), &text))
        }
        "profile open" => match crate::process::exec("/usr/bin/open", &[root], 5, None)? {
            Err(detail) => Some(fail(
                json,
                "internal",
                &format!("cannot open {root}: {detail}"),
            )),
            Ok(_) => Some(say_data(
                json,
                &json!({"profile": name, "dir": root}),
                &format!("opened {root}"),
            )),
        },
        "profile remove" => {
            if name == crate::profile::name(call)? {
                let message = format!(
                    "cannot remove profile {name} while using it; switch to another profile first"
                );
                return Some(usage_error(json, &message));
            }
            // refuseWhileRunning
            let live = live_sessions(name)?;
            if live > 0 {
                let (s, them) = if live == 1 { ("", "it") } else { ("s", "them") };
                let message = format!(
                    "cannot remove profile {name}: {live} session{s} still running; stop {them} first"
                );
                return Some(usage_error(json, &message));
            }
            let plist = format!("{home}/Library/LaunchAgents/com.mesa.automations.{name}.plist");
            if Path::new(&plist).exists() {
                let message = format!(
                    "cannot remove profile {name}: its automation scheduler is installed; run mesa --profile {name} automations uninstall first"
                );
                return Some(usage_error(json, &message));
            }
            let delete_vault = call.values.given("delete-vault");
            let vault = vault_of(&paths)?;
            if delete_vault && !vault.is_null() {
                for other in names(&home)?.iter().filter(|o| *o != name) {
                    if vault_of(&self::paths(&home, other)?)? == vault {
                        let message = format!(
                            "cannot delete {}: profile {other} uses it too; remove without deleting the vault",
                            vault.as_str()?
                        );
                        return Some(usage_error(json, &message));
                    }
                }
            }
            // killServer
            let socket = format!("mesa-{name}");
            match crate::tmux::run(&socket, &["kill-server"], None) {
                Err(failed) => return Some(failed.print(json)),
                Ok(ran) if !ran.ok && !crate::tmux::nothing_there(ran.detail().unwrap_or("")) => {
                    let message = format!("could not stop tmux: {}", ran.detail().unwrap_or(""));
                    return Some(fail(json, "internal", &message));
                }
                Ok(_) => {}
            }
            // deleteSecrets: the model keys, then every source's connection.
            let keys = crate::keyed::keys_service(name);
            let sources = format!("mesa.{name}.sources");
            let items = ["typesafe", "cloudflare"]
                .iter()
                .map(|p| (keys.as_str(), *p))
                .chain(
                    crate::connection::SOURCES
                        .iter()
                        .map(|(id, _)| (sources.as_str(), *id)),
                );
            for (service, account) in items {
                if let Err(message) = crate::keychain::delete(service, account)? {
                    return Some(crate::keychain::failed(json, &message));
                }
            }
            let _ = std::fs::remove_dir_all(root);
            let vault_deleted =
                delete_vault && vault.as_str().is_some_and(|v| Path::new(v).exists());
            if vault_deleted {
                let _ = std::fs::remove_dir_all(vault.as_str()?);
            }
            if app_profile()?.as_deref() == Some(name) {
                let _ = std::fs::remove_file(&app_file);
            }
            let shown = vault.as_str().unwrap_or("null");
            let text = if vault_deleted {
                format!("removed profile {name}; deleted {shown}")
            } else {
                format!("removed profile {name}; kept {shown}")
            };
            let data = json!({"profile": name, "vault": vault, "vaultDeleted": vault_deleted});
            Some(say_data(json, &data, &text))
        }
        _ => None,
    }
}

fn paths(home: &str, name: &str) -> Option<Value> {
    profile_paths::port::profile_paths(home.to_string(), name.to_string()).ok()
}

/// Its windows still running; no tmux, no sessions. A listing Rust cannot read goes to the original.
fn live_sessions(name: &str) -> Option<usize> {
    let socket = format!("mesa-{name}");
    Some(match crate::tmux::list_windows(&socket, None)? {
        crate::tmux::Listed::Missing => 0,
        crate::tmux::Listed::Rows(rows) => rows.iter().filter(|w| w["dead"] != true).count(),
    })
}
