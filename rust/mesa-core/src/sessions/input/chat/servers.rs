//! Only server names and disable flags leave the agent configuration.
use crate::cli::output::Failure;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub(super) fn configured(agent: &str, record: &Map<String, Value>) -> Result<Value, Failure> {
    let home = crate::profile::context::home();
    let home = Path::new(&home);
    let project = record
        .get("cwd")
        .and_then(Value::as_str)
        .or_else(|| record.get("worktree")?["path"].as_str());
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
    Ok(Value::Array(rows))
}
