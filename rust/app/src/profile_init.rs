//! profile/profile.ts `createProfile` (initProfile, then the vault laid out), and the commands over
//! it: `init` (profile/service.ts, recorded with no kind, so never a receipt) and `profile create`
//! (profilesService's create).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, say_data, usage_error};

pub(crate) const HEADER: &str = "Mesa profile config. Edit with `mesa config set <path> <value>`.";

/// `createProfile`: `(created, vaultCreated)`, or the failure core throws.
fn create(
    paths: &Value,
    vault: &str,
    agent: Option<&str>,
    settings: Option<Map<String, Value>>,
) -> Option<Result<(bool, Vec<&'static str>), Failure>> {
    let config_file = Path::new(paths["config"].as_str()?);
    let vault_path = Path::new(vault);
    // Judged first, so a vault only the original reads leaves nothing written.
    let accepts = crate::vault_layout::accepts(vault_path)?;
    let mut created = false;
    if !config_file.exists() {
        let mut input = settings.unwrap_or_default();
        let agent = agent
            .map(str::to_owned)
            .or_else(|| input.get("defaultAgent")?.as_str().map(str::to_owned));
        input.insert("vault".into(), json!(vault));
        match agent {
            Some(agent) => input.insert("defaultAgent".into(), json!(agent)),
            None => input.shift_remove("defaultAgent"),
        };
        input.insert("onboarding".into(), json!({"status": "active", "step": 0}));
        let file = config_file.to_str()?;
        let config = match crate::config::checked(&Value::Object(input)) {
            Ok(config) => config,
            Err(issues) => return Some(Err(crate::schema::invalid_config(file, &issues)?)),
        };
        let sessions = Path::new(paths["sessions"].as_str()?);
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(sessions)
            .ok()?;
        let text = crate::yaml::write(&config, Some(HEADER))?;
        created = crate::state::create_atomic(config_file, text.as_bytes(), 0o600)?;
    }
    let vault_created = if accepts {
        match crate::vault_layout::init(vault_path, false)? {
            Ok(made) => made,
            Err(failure) => return Some(Err(failure)),
        }
    } else {
        Vec::new()
    };
    Some(Ok((created, vault_created)))
}

use std::os::unix::fs::DirBuilderExt;

/// `mesa init --vault <path> [--agent <name>]`.
pub fn init(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let vault = crate::opened::absolute(call.values.value("vault")?)?;
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let profile = crate::profile::name(call)?;
    let paths = profile_paths::port::profile_paths(home, profile.clone()).ok()?;
    let (created, vault_created) = match create(&paths, &vault, call.values.value("agent"), None)? {
        Ok(done) => done,
        Err(failure) => return Some(failure.answer(json)),
    };
    let dir = paths["root"].as_str()?;
    let text = if created {
        format!(
            "initialised profile {profile} at {}",
            paths["config"].as_str()?
        )
    } else {
        format!("profile {profile} already initialised")
    };
    let data = json!({"profile": profile, "dir": dir, "created": created, "vaultCreated": vault_created, "receipt": null});
    Some(say_data(json, &data, &text))
}

/// `mesa profile create <name> (--vault <path> | --new-vault) [--copy-settings]`.
pub fn profile_create(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let name = call.one("name")?;
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    if !crate::profiles::valid(name) {
        let quoted = serde_json::to_string(name).ok()?;
        let message =
            format!("{quoted} is not a profile name: use 1 to 64 letters, digits, - or _");
        return Some(usage_error(json, &message));
    }
    let paths = profile_paths::port::profile_paths(home.clone(), name.to_owned()).ok()?;
    let root = paths["root"].as_str()?;
    if Path::new(root).exists() {
        return Some(usage_error(json, &format!("profile {name} already exists")));
    }
    let given = call.values.value("vault").filter(|v| !v.is_empty());
    let new_vault = call.values.given("new-vault");
    if given.is_some() == new_vault {
        return Some(usage_error(
            json,
            "choose a vault: --vault <path> or --new-vault",
        ));
    }
    let vault = match given {
        Some(v) => crate::opened::absolute(v)?,
        // profileVault(vaultChoices(...).suggested, name)
        None => format!("{home}/Documents/Mesa-{name}"),
    };
    if new_vault && Path::new(&vault).exists() {
        let message = format!("{vault} already exists; pass --vault {vault} to use it");
        return Some(usage_error(json, &message));
    }
    let settings = if call.values.given("copy-settings") {
        let mut config = match crate::config::open(call)? {
            Ok(config) => config.as_object()?.clone(),
            Err(code) => return Some(code),
        };
        config.shift_remove("vault");
        config.shift_remove("keys");
        Some(config)
    } else {
        None
    };
    let (_, vault_created) = match create(&paths, &vault, None, settings)? {
        Ok(done) => done,
        Err(failure) => return Some(failure.answer(json)),
    };
    let data = json!({"profile": name, "dir": root, "vault": vault, "vaultCreated": vault_created});
    Some(say_data(
        json,
        &data,
        &format!("created profile {name} with vault {vault}"),
    ))
}
