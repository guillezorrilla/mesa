//! Claude Code's apps: the servers of the person, the project and its plugins, and the claude.ai
//! connectors it has met here.

use serde_json::{Value, json};

use super::{App, Listed, Origin, key, label, names, plugin_servers, upward};

pub(super) const CONNECTOR: &str = "claude.ai ";

/// The apps in `folders`; with `every`, also those the person added for another folder, as Claude
/// Code decides which folder a session's are kept under.
pub(super) fn listed(folders: &[&str], every: bool) -> Listed {
    let mut found = Listed::default();
    let (own, settings) = crate::agents::first_run::trust::claude();
    let own = found.json(&own);
    found.servers(&own["mcpServers"], Origin::User);
    let mut off: Vec<&Value> = Vec::new();
    for (path, project) in own["projects"].as_object().into_iter().flatten() {
        let here = folders.contains(&path.as_str());
        if here || every {
            found.servers(&project["mcpServers"], Origin::Local);
        }
        if here {
            let lists = ["disabledMcpServers", "disabledMcpjsonServers"];
            off.extend(
                lists
                    .iter()
                    .filter_map(|list| project[list].as_array())
                    .flatten(),
            );
        }
    }
    for dir in upward(folders) {
        let servers = found.json(&dir.join(".mcp.json"))["mcpServers"].take();
        found.servers(&servers, Origin::Project);
    }
    let mut seen: Vec<String> = Vec::new();
    for folder in folders {
        let claude = settings.to_string_lossy();
        for (id, install, disabled) in
            crate::skills::service::installed_plugins(&claude, Some(folder))
        {
            // A project's own settings may turn one on that the person's turn off.
            if (disabled && !every) || seen.contains(&install) {
                continue;
            }
            let plugin = id.split('@').next().unwrap_or_default();
            let servers = plugin_servers(install.as_ref(), ".claude-plugin/plugin.json");
            let named = servers
                .into_iter()
                .map(|(name, set)| (format!("plugin:{plugin}:{name}"), set));
            found.servers(&Value::Object(named.collect()), Origin::Plugin);
            seen.push(install);
        }
    }
    // Those Claude Code last found signed out.
    let waits = crate::shared::state::read_object(&settings.join("mcp-needs-auth-cache.json"));
    let met = own["claudeAiMcpEverConnected"]
        .as_array()
        .into_iter()
        .flatten();
    let mut connectors: Vec<&str> = met.filter_map(Value::as_str).collect();
    connectors.extend(waits.keys().map(String::as_str));
    connectors.retain(|name| name.starts_with(CONNECTOR));
    connectors.sort_unstable();
    connectors.dedup();
    found.apps.extend(connectors.into_iter().map(|name| App {
        approved: Vec::new(),
        name: name.to_owned(),
        origin: Origin::Connector,
        signed_in: Some(true),
        disabled: false,
        id: None,
        remote: true,
    }));
    for app in &mut found.apps {
        if waits.contains_key(&app.name) {
            app.signed_in = Some(false);
        }
        app.disabled |= off.iter().any(|name| **name == app.name);
    }
    found
}

/// The `deniedMcpServers` that keeps `off` from a session: a file that does not read adds no name to
/// those the person turned off.
pub(super) fn denied(folders: &[&str], off: &[Value]) -> Value {
    let keys: Vec<String> = names(off).map(key).collect();
    let mut all: Vec<String> = names(off).map(str::to_owned).collect();
    // A connector of that name that Claude Code has not met here yet.
    all.extend(names(off).map(|name| format!("{CONNECTOR}{}", label(name))));
    let here = listed(folders, true).apps.into_iter().map(|app| app.name);
    all.extend(here.filter(|name| keys.contains(&key(name))));
    all.sort_unstable();
    all.dedup();
    all.iter().map(|name| json!({"serverName": name})).collect()
}
