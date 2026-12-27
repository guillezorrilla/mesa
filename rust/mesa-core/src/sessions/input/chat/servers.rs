//! Only server names and disable flags leave the agent configuration.
use crate::cli::{dispatch::Call, output::Failure};
use crate::sessions::{
    host::{mode_kept, session},
    start::launch,
};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub(super) fn configured(
    call: &Call,
    agent: &str,
    record: &Map<String, Value>,
) -> Result<Value, Failure> {
    let home = crate::profile::context::home();
    let home = Path::new(&home);
    let dir = record
        .get("project")
        .and_then(Value::as_str)
        .and_then(|name| launch::project_dir(call, name)?.ok().flatten());
    let folder = launch::folder_of(record, dir.as_deref()).ok();
    let project = folder.as_deref();
    let mut rows = Vec::new();
    let mut load = |file: PathBuf, source: &str| -> Result<(), Failure> {
        let raw = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            _ => return Err(Failure::internal("Cannot read MCP configuration")),
        };
        let value = if agent == "codex" {
            crate::shared::formats::toml::parse(&raw)
        } else {
            serde_json::from_str(&raw).ok()
        }
        .ok_or_else(|| Failure::usage("Could not parse MCP configuration"))?;
        let mut append = |servers: &Value, scope: &str| {
            if let Some(map) = servers.as_object() {
                for (name, settings) in map {
                    rows.push(json!({"name":name,"source":scope,"disabled":settings["enabled"]==false || settings["disabled"]==true}));
                }
            }
        };
        append(
            &value[if agent == "codex" {
                "mcp_servers"
            } else {
                "mcpServers"
            }],
            source,
        );
        if agent == "claude"
            && let Some(path) = project
        {
            append(&value["projects"][path]["mcpServers"], "Local");
        }
        Ok(())
    };
    match agent {
        "codex" => load(crate::hooks::codex::home(home).join("config.toml"), "User")?,
        "claude" => load(crate::agents::first_run::trust::claude().0, "User")?,
        "antigravity" => load(crate::agents::antigravity::mounts::mcp_path(home), "User")?,
        _ => return Err(Failure::usage("No MCP configuration for this agent")),
    }
    if let Some(path) = project {
        match agent {
            "codex" => load(Path::new(path).join(".codex/config.toml"), "Project")?,
            "claude" => load(Path::new(path).join(".mcp.json"), "Project")?,
            _ => {}
        }
    }
    if agent == "claude" {
        let file = session::journal_file(call, call.arg("session"));
        let text = session::read_journal(&file)
            .ok_or_else(|| Failure::internal("Cannot read the session journal"))?;
        let since = mode_kept::started_at(record);
        let init = text
            .lines()
            .rev()
            .filter(|line| line.contains("\"init\""))
            .find_map(|line| {
                let mut row = serde_json::from_str::<Value>(line).ok()?;
                let event = &row["event"];
                (row["at"].as_str()? >= since
                    && event["type"] == "system"
                    && event["subtype"] == "init")
                    .then(|| row["event"].take())
            });
        if let Some(servers) = init
            .as_ref()
            .and_then(|event| event["mcp_servers"].as_array())
        {
            for server in servers {
                let Some(name) = server["name"].as_str() else {
                    continue;
                };
                // A server error can include secrets. Expose only the known status.
                let status = match server["status"].as_str() {
                    Some("connected") => "Connected",
                    Some("failed") => "Failed",
                    Some("pending") => "Pending",
                    Some("needs-auth") => "Sign-in required",
                    Some("disabled") => "Disabled",
                    _ => continue,
                };
                rows.push(json!({"source":"Session","name":name,"status":status,"disabled":status=="Disabled"}));
            }
        }
    }
    Ok(Value::Array(rows))
}
