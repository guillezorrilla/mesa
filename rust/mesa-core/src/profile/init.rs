//! profile/profile.ts `createProfile` (initProfile, then the vault laid out), and the commands over
//! it: `init` (profile/service.ts, recorded with no kind, so never a receipt) and `profile create`
//! (profilesService's create).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};

pub(crate) const HEADER: &str = "Mesa profile config. Edit with `mesa config set <path> <value>`.";

/// Why no profile is called secrets on Linux.
pub(crate) const SECRETS: &str =
    "a profile cannot be named secrets: ~/.mesa/secrets is where Mesa keeps its secrets";

/// `createProfile`: `(created, vaultCreated)`, or the failure core throws.
pub(crate) fn create(
    paths: &Value,
    vault: &str,
    agent: Option<&str>,
    settings: Option<Map<String, Value>>,
) -> Result<(bool, Vec<&'static str>), Failure> {
    // profilePaths gives every one of its keys a string.
    let path = |key: &str| paths[key].as_str().unwrap_or_default().to_owned();
    let file = path("config");
    let config_file = Path::new(&file);
    if crate::shared::keychain::is_the_folder(Path::new(&path("root"))) {
        return Err(Failure::usage(SECRETS));
    }
    let vault_path = Path::new(vault);
    let unwritten = |e: std::io::Error, syscall: &str, at: &str| {
        Failure::internal(crate::shared::state::node_error(&e, syscall, at))
    };
    // Judged first, so a vault that does not read leaves nothing written.
    let accepts = crate::vault::layout::accepts(vault_path).ok_or_else(|| {
        let e = std::fs::read_dir(vault_path)
            .err()
            .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
        unwritten(e, "scandir", vault)
    })?;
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
        let config = crate::profile::config::checked(&Value::Object(input))
            .map_err(|issues| crate::shared::formats::schema::invalid_config(&file, &issues))?;
        let sessions = path("sessions");
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&sessions)
            .map_err(|e| unwritten(e, "mkdir", &sessions))?;
        let text = crate::shared::formats::yaml::write(&config, Some(HEADER));
        created = crate::shared::state::create_atomic(config_file, text.as_bytes(), 0o600)
            .ok_or_else(|| {
                let e = std::fs::metadata(path("root"))
                    .err()
                    .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
                unwritten(e, "open", &file)
            })?;
    }
    if !accepts {
        return Ok((created, Vec::new()));
    }
    let made = crate::vault::layout::init(vault_path, false).unwrap_or_else(|| {
        let e = std::fs::create_dir_all(vault_path)
            .err()
            .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
        Err(unwritten(e, "mkdir", vault))
    })?;
    Ok((created, made))
}

use std::os::unix::fs::DirBuilderExt;

/// `ctx.absolute(path)`, or what node's process.cwd() throws when the folder is gone.
fn absolute(json: bool, path: &str) -> Result<String, ExitCode> {
    crate::sessions::record::opened::absolute(path).ok_or_else(|| {
        let message = "ENOENT: no such file or directory, uv_cwd";
        crate::cli::output::fail(json, "internal", message)
    })
}

/// node's `homedir()`: HOME, else the account's home (profile/context.rs `path_of` reads it so).
fn home() -> String {
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::home_dir().map(|h| h.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// profileVault(vaultChoices(...).suggested, name): where a new profile's vault goes.
pub(crate) fn suggested_vault(name: &str) -> String {
    format!("{}/Documents/Mesa-{name}", home())
}

/// `mesa init --vault <path> [--agent <name>]`.
pub fn init(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // The prelude refuses an init without its required --vault.
    let vault = match absolute(json, call.values.value("vault").unwrap_or_default()) {
        Ok(vault) => vault,
        Err(code) => return Some(code),
    };
    let profile = crate::profile::context::current(call);
    let paths = json!({
        "root": crate::profile::context::path_of(call, "root"),
        "config": crate::profile::context::path_of(call, "config"),
        "sessions": crate::profile::context::path_of(call, "sessions"),
    });
    let (created, vault_created) = match create(&paths, &vault, call.values.value("agent"), None) {
        Ok(done) => done,
        Err(failure) => return Some(failure.answer(json)),
    };
    if created && call.values.value("agent").is_none() {
        crate::agents::sign_in::default_agent::settle(call);
    }
    let dir = &paths["root"];
    let text = if created {
        format!(
            "initialised profile {profile} at {}",
            paths["config"].as_str().unwrap_or_default()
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
    let name = call.arg("name");
    let home = home();
    if !crate::profile::profiles::valid(name) {
        let quoted = serde_json::to_string(name).unwrap_or_default();
        let message =
            format!("{quoted} is not a profile name: use 1 to 64 letters, digits, - or _");
        return Some(usage_error(json, &message));
    }
    // A valid name always has its paths.
    let paths =
        profile_paths::port::profile_paths(home.clone(), name.to_owned()).unwrap_or_default();
    let root = paths["root"].as_str().unwrap_or_default();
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
        Some(v) => match absolute(json, v) {
            Ok(vault) => vault,
            Err(code) => return Some(code),
        },
        None => suggested_vault(name),
    };
    if new_vault && Path::new(&vault).exists() {
        let message = format!("{vault} already exists; pass --vault {vault} to use it");
        return Some(usage_error(json, &message));
    }
    let settings = if call.values.given("copy-settings") {
        let mut config = match crate::profile::config::opened_own(call) {
            // A loaded config is a map (ConfigSchema is an object).
            Ok(config) => config.as_object().cloned().unwrap_or_default(),
            Err(failure) => return Some(failure.answer(json)),
        };
        config.shift_remove("vault");
        config.shift_remove("keys");
        Some(config)
    } else {
        None
    };
    let (_, vault_created) = match create(&paths, &vault, None, settings) {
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
