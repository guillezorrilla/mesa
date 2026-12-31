//! profile/profiles.ts `profilesService`: `profile list` (every initialised profile under ~/.mesa,
//! by name, with its vault, projects, live windows, last use, and whether it is this one or the
//! app's), and `profile use|open|remove|rename`.

use std::path::Path;
use std::process::ExitCode;
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

use crate::api::kept::sealed;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data, usage_error};

/// A path of `paths` by its key.
fn at<'a>(paths: &'a Value, key: &str) -> &'a str {
    paths[key].as_str().unwrap_or_default()
}

/// A Node fs error in core's words, as the answer.
fn fs_failed(json: bool, e: &std::io::Error, syscall: &str, path: &str) -> ExitCode {
    Failure::internal(crate::shared::state::node_error(e, syscall, path)).answer(json)
}

/// `appProfile`: the app's profile file trimmed, when there is one.
fn app_profile(json: bool, app_file: &Path) -> Result<Option<String>, ExitCode> {
    if !app_file.exists() {
        return Ok(None);
    }
    let text = crate::shared::state::read_text(app_file).map_err(|f| f.answer(json))?;
    Ok(Some(
        crate::shared::formats::schema::js_trim(&text).to_string(),
    ))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(list(call).unwrap_or_else(|code| code))
}

/// `list`.
fn list(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let home = crate::profile::context::home();
    let dir = Path::new(&home).join(".mesa");
    let current = crate::profile::context::current(call);
    let app = app_profile(json, &dir.join(".app-profile"))?.unwrap_or_else(|| "default".into());
    let mut rows = Vec::new();
    for name in names(json, &home)? {
        let paths = paths(&home, &name);
        let file = |key: &str| Path::new(at(&paths, key));
        let vault = vault_of(&paths);
        let registry = file("registry");
        let projects = crate::projects::registry::registry(registry)
            .ok_or_else(|| {
                let message = format!("{} does not read", registry.display());
                fail(json, "invalid_config", &message)
            })?
            .len();
        let changed = ["sessions", "config"]
            .iter()
            .map(|key| {
                let modified = std::fs::metadata(file(key))
                    .and_then(|m| m.modified())
                    .ok()?;
                Some(modified.duration_since(UNIX_EPOCH).ok()?.as_millis() as i64)
            })
            .map(|ms| ms.unwrap_or(0))
            .max()
            .unwrap_or(0);
        rows.push(json!({
            "name": name,
            "dir": paths["root"],
            "vault": vault,
            "projects": projects,
            "liveSessions": live_sessions(&name),
            "lastUsed": crate::shared::state::iso(changed),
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
    Ok(say_data(json, &Value::Array(rows), &text))
}

/// `names`: the initialised profiles, sorted.
fn names(json: bool, home: &str) -> Result<Vec<String>, ExitCode> {
    let dir = Path::new(home).join(".mesa");
    let mut names = Vec::new();
    if dir.exists() {
        let shown = dir.display().to_string();
        let entries =
            std::fs::read_dir(&dir).map_err(|e| fs_failed(json, &e, "scandir", &shown))?;
        // A name that is not UTF-8 is no profile name.
        for name in entries
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
        {
            if valid(&name) && Path::new(at(&paths(home, &name), "config")).exists() {
                names.push(name);
            }
        }
    }
    names.sort();
    Ok(names)
}

/// `PROFILE_NAME`: 1 to 64 letters, digits, - or _.
pub fn valid(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `profileName`: the name, or its usage error.
fn named(json: bool, name: &str) -> Result<(), ExitCode> {
    if valid(name) {
        return Ok(());
    }
    let quoted = serde_json::to_string(name).unwrap_or_default();
    let message = format!("{quoted} is not a profile name: use 1 to 64 letters, digits, - or _");
    Err(usage_error(json, &message))
}

/// `existing`: an initialised profile's paths; `profileName`'s usage error, or not_found.
fn existing(json: bool, home: &str, name: &str) -> Result<Value, ExitCode> {
    named(json, name)?;
    let paths = paths(home, name);
    if !Path::new(at(&paths, "config")).exists() {
        return Err(fail(json, "not_found", &format!("no profile {name}")));
    }
    Ok(paths)
}

/// `vaultOf`: the config's vault, null when it does not read.
fn vault_of(paths: &Value) -> Value {
    match crate::profile::config::read(Path::new(at(paths, "config"))) {
        Ok(Some(config)) => config["vault"].clone(),
        _ => Value::Null,
    }
}

/// `profile use|open|remove`.
pub fn admin(call: &Call) -> Option<ExitCode> {
    Some(admin_in(call).unwrap_or_else(|code| code))
}

fn admin_in(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let home = crate::profile::context::home();
    let name = call.arg("name");
    let app_file = Path::new(&home).join(".mesa/.app-profile");
    if call.name == "profile remove" && !call.values.given("yes") {
        // The CLI's terminal confirm, before core runs; cli/checks.rs refuses without a terminal.
        let vault = if call.values.given("delete-vault") {
            "and DELETES its vault"
        } else {
            "and keeps its vault"
        };
        let question = format!(
            "Remove profile {name}? This stops its sessions' server, forgets its projects and keys, {vault}."
        );
        if !crate::decisions::guardrail::gate::confirm(&question) {
            return Err(usage_error(json, "nothing was removed"));
        }
    }
    let paths = existing(json, &home, name)?;
    let root = at(&paths, "root");
    match call.name.as_str() {
        "profile use" => {
            crate::shared::state::written(&app_file, format!("{name}\n").as_bytes(), 0o600)
                .map_err(|f| f.answer(json))?;
            let text = format!("the app opens profile {name}");
            Ok(say_data(json, &json!({"profile": name}), &text))
        }
        "profile open" => {
            crate::shared::system::needs_mac("opening a folder in Finder")
                .map_err(|refused| refused.answer(json))?;
            match crate::shared::process::exec("/usr/bin/open", &[root], 5, None) {
                Some(Ok(_)) => Ok(say_data(
                    json,
                    &json!({"profile": name, "dir": root}),
                    &format!("opened {root}"),
                )),
                failed => {
                    let detail = failed
                        .and_then(Result::err)
                        .unwrap_or_else(|| "open did not answer".into());
                    Err(fail(
                        json,
                        "internal",
                        &format!("cannot open {root}: {detail}"),
                    ))
                }
            }
        }
        // "profile remove", the last the unit routes here.
        _ => {
            if name == crate::profile::context::current(call) {
                let message = format!(
                    "cannot remove profile {name} while using it; switch to another profile first"
                );
                return Err(usage_error(json, &message));
            }
            if let Some(message) = running(&home, name, "remove") {
                return Err(usage_error(json, &message));
            }
            let delete_vault = call.values.given("delete-vault");
            let vault = vault_of(&paths);
            if let Some(shown) = vault.as_str().filter(|_| delete_vault) {
                for other in names(json, &home)?.iter().filter(|o| *o != name) {
                    if vault_of(&self::paths(&home, other)) == vault {
                        let message = format!(
                            "cannot delete {shown}: profile {other} uses it too; remove without deleting the vault"
                        );
                        return Err(usage_error(json, &message));
                    }
                }
            }
            kill_server(json, name)?;
            delete_secrets(name)
                .map_err(|message| crate::shared::keychain::failed(json, &message))?;
            // A company library's versions are read-only folders, which the next line cannot empty.
            let _ = crate::library::versions::folder::remove(&Path::new(&root).join("library"));
            let _ = std::fs::remove_dir_all(root);
            let deleted = vault
                .as_str()
                .filter(|v| delete_vault && Path::new(v).exists());
            if let Some(v) = deleted {
                let _ = std::fs::remove_dir_all(v);
            }
            if app_profile(json, &app_file)?.as_deref() == Some(name) {
                let _ = std::fs::remove_file(&app_file);
            }
            let shown = vault.as_str().unwrap_or("null");
            let text = if deleted.is_some() {
                format!("removed profile {name}; deleted {shown}")
            } else {
                format!("removed profile {name}; kept {shown}")
            };
            let data = json!({"profile": name, "vault": vault, "vaultDeleted": deleted.is_some()});
            Ok(say_data(json, &data, &text))
        }
    }
}

/// `refuseWhileRunning`: why `doing` must wait, while windows run or the scheduler or the Slack listener is installed.
fn running(home: &str, name: &str, doing: &str) -> Option<String> {
    let live = live_sessions(name);
    if live > 0 {
        let (s, them) = if live == 1 { ("", "it") } else { ("s", "them") };
        return Some(format!(
            "cannot {doing} profile {name}: {live} session{s} still running; stop {them} first"
        ));
    }
    [
        ("automations", "automation scheduler", "automations uninstall"),
        ("slack", "Slack listener", "slack serve --uninstall"),
    ]
    .iter()
    .find(|(agent, ..)| crate::shared::launch_agent::installed(home, agent, name))
    .map(|(_, what, command)| {
        format!(
            "cannot {doing} profile {name}: its {what} is installed; run mesa --profile {name} {command} first"
        )
    })
}

/// tmux `killServer` of the profile's socket: nothing there is no failure.
fn kill_server(json: bool, name: &str) -> Result<(), ExitCode> {
    let socket = format!("mesa-{name}");
    match crate::sessions::window::tmux::run(&socket, &["kill-server"], None) {
        Err(failed) => Err(failed.print(json)),
        Ok(ran)
            if !ran.ok
                && !crate::sessions::window::tmux::nothing_there(ran.detail().unwrap_or("")) =>
        {
            let message = format!("could not stop tmux: {}", ran.detail().unwrap_or(""));
            Err(fail(json, "internal", &message))
        }
        Ok(_) => Ok(()),
    }
}

/// `KEY_PROVIDERS`, `SOURCE_IDS`, Slack's tokens, the shares, then API Studio's keys: every Keychain item a profile's name is in.
fn items(name: &str) -> Vec<(String, &'static str)> {
    let keys = crate::profile::keyed::keys_service(name);
    let sources = format!("mesa.{name}.sources");
    let slack = crate::slack::tokens::service(name);
    let shares = crate::sessions::share::kept::service(name);
    ["typesafe", "cloudflare"]
        .iter()
        .map(|p| (keys.clone(), *p))
        .chain(
            crate::sources::connection::SOURCES
                .iter()
                .map(|(id, _)| (sources.clone(), *id)),
        )
        .chain(
            crate::slack::tokens::ACCOUNTS
                .iter()
                .map(|account| (slack.clone(), *account)),
        )
        .chain([
            (shares.clone(), crate::sessions::share::kept::ACCOUNT),
            (shares, crate::sessions::share::bucket::keys::ACCOUNT),
        ])
        .chain(crate::company::ACCOUNTS.map(|account| (crate::company::service(name), account)))
        .chain(sealed::ACCOUNTS.map(|account| (sealed::service(name), account)))
        .collect()
}

/// Whether this Mac has the profile `name`, beside the one at `root`.
pub(crate) fn beside(root: &Path, name: &str) -> bool {
    let all = root.parent();
    all.is_some_and(|all| all.join(name).join("config.yaml").exists())
}

/// Every profile and the vault its config names; one whose config does not read has none here.
pub(crate) fn vaults(call: &Call) -> Vec<(String, std::path::PathBuf)> {
    let home = crate::profile::context::home();
    let names = names(call.json, &home).unwrap_or_default();
    let vault = |name: String| {
        let vault = vault_of(&paths(&home, &name)).as_str()?.to_owned();
        Some((name, vault.into()))
    };
    names.into_iter().filter_map(vault).collect()
}

/// What profile `name` is signed in to, by the name people know it by: only whether a key is there, never
/// the key.
pub(crate) fn signed_in(name: &str) -> Result<Vec<String>, String> {
    // What is kept there is no sign-in.
    let others = [
        crate::sessions::share::kept::service(name),
        crate::company::service(name),
        sealed::service(name),
    ];
    let mut found: Vec<String> = Vec::new();
    for (service, account) in items(name)
        .iter()
        .filter(|(service, _)| !others.contains(service))
    {
        let kept =
            crate::shared::keychain::answered(crate::shared::keychain::get(service, account))?;
        let label = match *account {
            "typesafe" => "the TypeSafe key of the Decision model",
            "cloudflare" => "the Cloudflare key of the Decision model",
            _ if *service == crate::slack::tokens::service(name) => "Slack",
            source => crate::sources::connection::label(source),
        };
        if kept.is_some() && !found.iter().any(|f| f == label) {
            found.push(label.to_owned());
        }
    }
    if crate::shared::keychain::answered(crate::profile::keyed::pairing(name))?.is_some() {
        found.push("the paired phone".to_owned());
    }
    Ok(found)
}

/// `deleteSecrets`: the model keys, every source's connection, Slack's tokens, then the shares.
fn delete_secrets(name: &str) -> Result<(), String> {
    for (service, account) in items(name) {
        crate::shared::keychain::answered(crate::shared::keychain::delete(&service, account))?;
    }
    Ok(())
}

/// `copySecrets`: each model key (its addedAt, else now) and each connection that reads, written
/// under `to`.
fn copy_secrets(from: &str, to: &str) -> Result<(), String> {
    for provider in ["typesafe", "cloudflare"] {
        if let Some((key, added)) =
            crate::shared::keychain::answered(crate::profile::keyed::read_key(from, provider))?
        {
            let added = added.unwrap_or_else(|| json!(crate::shared::state::now_iso()));
            let text =
                crate::shared::formats::js_json::compact(&json!({"key": key, "addedAt": added}));
            crate::shared::keychain::answered(crate::shared::keychain::set(
                &crate::profile::keyed::keys_service(to),
                provider,
                &text,
            ))?;
        }
    }
    for (source, _) in crate::sources::connection::SOURCES {
        if let Some(connection) =
            crate::shared::keychain::answered(crate::sources::connection::read(from, source))?
        {
            crate::shared::keychain::answered(crate::sources::connection::write(
                to,
                source,
                &connection,
            ))?;
        }
    }
    if let Some(tokens) = crate::slack::tokens::read(from).map_err(|f| f.message)? {
        crate::slack::tokens::write(to, &tokens).map_err(|f| f.message)?;
    }
    crate::company::copy(from, to)?;
    sealed::copy(from, to)?;
    crate::sessions::share::kept::copy(from, to)
}

/// `profile rename`: the folder, its tmux server and its Keychain items moved to the new name,
/// absolute paths under the old folder rewritten in the registry and session records.
pub fn rename(call: &Call) -> Option<ExitCode> {
    Some(rename_in(call).unwrap_or_else(|code| code))
}

fn rename_in(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let home = crate::profile::context::home();
    let (from, to) = (call.arg("old"), call.arg("new"));
    let old = existing(json, &home, from)?;
    named(json, to)?;
    let next = paths(&home, to);
    let (old_root, next_root) = (at(&old, "root"), at(&next, "root"));
    if crate::shared::keychain::is_the_folder(Path::new(next_root)) {
        return Err(usage_error(json, crate::profile::init::SECRETS));
    }
    if Path::new(next_root).exists() {
        return Err(usage_error(json, &format!("profile {to} already exists")));
    }
    if let Some(message) = running(&home, from, "rename") {
        return Err(usage_error(json, &message));
    }
    // Project folders only: Finder leaves a .DS_Store beside them.
    let worktrees = Path::new(at(&old, "worktrees"));
    let scandir = |dir: &Path| {
        std::fs::read_dir(dir)
            .map_err(|e| fs_failed(json, &e, "scandir", &dir.display().to_string()))
    };
    if worktrees.exists() {
        for entry in scandir(worktrees)?.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir())
                && scandir(&entry.path())?.next().is_some()
            {
                let message = format!(
                    "cannot rename profile {from}: it has worktrees, which git knows by their folder; remove them first"
                );
                return Err(usage_error(json, &message));
            }
        }
    }
    kill_server(json, from)?;
    // Copied before the move and deleted after it, so a failure loses no key.
    copy_secrets(from, to).map_err(|message| crate::shared::keychain::failed(json, &message))?;
    std::fs::rename(old_root, next_root)
        .map_err(|e| fs_failed(json, &e, "rename", &format!("{old_root}' -> '{next_root}")))?;
    let sessions = Path::new(at(&next, "sessions"));
    let mut files = vec![std::path::PathBuf::from(at(&next, "registry"))];
    if sessions.exists() {
        for entry in scandir(sessions)?.flatten() {
            let path = entry.path();
            if path.to_string_lossy().ends_with(".json") {
                files.push(path);
            }
        }
    }
    for file in files.iter().filter(|f| f.exists()) {
        let text = crate::shared::state::read_text(file).map_err(|f| f.answer(json))?;
        let moved = text.replace(&format!("{old_root}/"), &format!("{next_root}/"));
        if moved != text {
            crate::shared::state::written(file, moved.as_bytes(), 0o600)
                .map_err(|f| f.answer(json))?;
        }
    }
    delete_secrets(from).map_err(|message| crate::shared::keychain::failed(json, &message))?;
    let app_file = Path::new(&home).join(".mesa/.app-profile");
    if app_profile(json, &app_file)?.as_deref() == Some(from) {
        crate::shared::state::written(&app_file, format!("{to}\n").as_bytes(), 0o600)
            .map_err(|f| f.answer(json))?;
    }
    let data = json!({"from": from, "to": to, "dir": next_root});
    Ok(say_data(
        json,
        &data,
        &format!("renamed profile {from} to {to}"),
    ))
}

/// `profilePaths(home, name)`; every name this module passes is one `valid` took.
fn paths(home: &str, name: &str) -> Value {
    profile_paths::port::profile_paths(home.to_string(), name.to_string()).unwrap_or_default()
}

/// Its windows still running; no tmux, no sessions (a listing that does not read is none, as
/// core's catch reads it).
fn live_sessions(name: &str) -> usize {
    let socket = format!("mesa-{name}");
    match crate::sessions::window::tmux::list_windows(&socket, None) {
        Some(crate::sessions::window::tmux::Listed::Rows(rows)) => {
            rows.iter().filter(|w| w["dead"] != true).count()
        }
        _ => 0,
    }
}
