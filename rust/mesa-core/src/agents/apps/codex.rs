//! Codex's apps: the servers of its config and its plugins, and the ChatGPT connectors whose tools it
//! keeps a copy of.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use super::{App, Listed, Origin, key, names, plugin_servers, upward};
use crate::cli::output::Failure;
use crate::shared::formats::js_json::compact;
use crate::shared::state::read_object;

pub(super) fn listed(folders: &[&str]) -> Listed {
    let mut found = Listed::default();
    let home = crate::profile::context::home();
    let codex = crate::hooks::codex::home(Path::new(&home));
    let toml = crate::shared::formats::toml::parse;
    let own = found.read(&codex.join("config.toml"), toml);
    found.servers(&own["mcp_servers"], Origin::User);
    for dir in upward(folders).iter().map(|dir| dir.join(".codex")) {
        if dir != codex {
            let project = found.read(&dir.join("config.toml"), toml);
            found.servers(&project["mcp_servers"], Origin::Project);
        }
    }
    for (id, set) in own["plugins"].as_object().into_iter().flatten() {
        if let Some((plugin, market)) = id.rsplit_once('@').filter(|_| set["enabled"] != false) {
            plugin_apps(
                &mut found,
                &codex.join("plugins/cache").join(market).join(plugin),
                id,
                set,
            );
        }
    }
    connectors(
        &mut found,
        &codex.join("cache/codex_apps_tools"),
        &own["apps"],
    );
    found
}

/// The servers of the plugin `id`, of each version in `folder`, as its config `set` has them.
fn plugin_apps(found: &mut Listed, folder: &Path, id: &str, set: &Value) {
    for version in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        for (name, server) in plugin_servers(&version.path(), ".codex-plugin/plugin.json") {
            let known = |app: &App| app.name == name && app.id.as_deref() == Some(id);
            if !found.apps.iter().any(known) {
                found.apps.push(App {
                    disabled: set["mcp_servers"][&name]["enabled"] == false,
                    remote: server.get("url").is_some(),
                    origin: Origin::Plugin,
                    signed_in: None,
                    id: Some(id.to_owned()),
                    name,
                });
            }
        }
    }
}

/// The ChatGPT connectors with a tool in the copies in `folder`, which Codex has of those signed in.
fn connectors(found: &mut Listed, folder: &Path, set: &Value) {
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let copy = read_object(&file.path());
        let tools = copy.get("tools").and_then(Value::as_array);
        for tool in tools.into_iter().flatten() {
            let text = |key: &str| tool[key].as_str().filter(|text| !text.is_empty());
            let Some(id) = text("connector_id") else {
                continue;
            };
            if !found.apps.iter().any(|app| app.id.as_deref() == Some(id)) {
                found.apps.push(App {
                    name: text("connector_name").unwrap_or(id).to_owned(),
                    origin: Origin::Connector,
                    signed_in: Some(true),
                    disabled: set[id]["enabled"] == false,
                    id: Some(id.to_owned()),
                    remote: true,
                });
            }
        }
    }
}

/// The settings that keep `off` from a session. Codex refuses to start on a server that it has not,
/// so only those it has are named, and a config that does not read refuses the start.
pub(super) fn denied(folders: &[&str], off: &[Value]) -> Result<Vec<String>, Failure> {
    let found = listed(folders);
    if let Some(problem) = found.problem {
        let message = format!("its apps cannot be turned off: {}", problem.message);
        return Err(Failure::new(problem.code, message));
    }
    let keys: Vec<String> = names(off).map(key).collect();
    let met = found.apps.iter().any(|app| app.origin == Origin::Connector);
    // A connector of another agent that the copies do not have may be one added since.
    let unknown = off.iter().any(|app| {
        let name = app["name"].as_str().unwrap_or_default();
        let same = |own: &App| own.origin == Origin::Connector && key(&own.name) == key(name);
        name.starts_with(super::claude::CONNECTOR) && !found.apps.iter().any(same)
    });
    // One table of each, as a later `-c` of a table takes the place of the one before.
    let mut servers: BTreeMap<String, &str> = BTreeMap::new();
    let mut plugins: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut ids: Vec<&str> = off
        .iter()
        .filter_map(|app| app["connector"].as_str())
        .collect();
    for app in found
        .apps
        .iter()
        .filter(|app| keys.contains(&key(&app.name)))
    {
        let name = quoted(&app.name);
        match (app.origin, app.id.as_deref()) {
            (Origin::Connector, Some(id)) => ids.push(id),
            (Origin::Plugin, Some(id)) => {
                let own = plugins.entry(quoted(id)).or_default();
                own.push(format!("{name}={{enabled=false}}"));
            }
            // With a transport that does nothing: the folder's own config may not be trusted yet,
            // and is then not there to give one.
            _ => {
                servers.entry(name).or_insert(match app.remote {
                    true => "url=\"http://127.0.0.1:1\"",
                    false => "command=\"true\"",
                });
            }
        }
    }
    let servers = servers
        .iter()
        .map(|(name, way)| format!("{name}={{{way},enabled=false}}"));
    let plugins = plugins
        .iter()
        .map(|(id, own)| format!("{id}={{mcp_servers={{{}}}}}", own.join(",")));
    let tables = [
        ("mcp_servers", servers.collect::<Vec<_>>()),
        ("plugins", plugins.collect()),
    ];
    let mut set: Vec<String> = tables
        .iter()
        .filter(|(_, entries)| !entries.is_empty())
        .map(|(table, entries)| format!("{table}={{{}}}", entries.join(",")))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let plain = |id: &&str| {
        id.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    // With no copy of their tools, no connector can be told from another.
    if met && !unknown && ids.iter().all(plain) {
        set.extend(ids.iter().map(|id| format!("apps.{id}.enabled=false")));
    } else {
        set.push("features.apps=false".into());
    }
    Ok(set
        .into_iter()
        .flat_map(|set| ["-c".to_owned(), set])
        .collect())
}

/// `text` as a TOML string, which a JSON one is.
fn quoted(text: &str) -> String {
    compact(&json!(text))
}
