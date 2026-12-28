//! One complete snapshot from the session's agent. An empty list supersedes an older one.

use serde_json::{Map, Value, json};

use super::{HOSTED_COMMANDS, command, text};
use crate::cli::dispatch::Call;
use crate::sessions::host::{client, mode_kept, session};

pub(super) fn current(
    call: &Call,
    record: &Map<String, Value>,
    project: Option<&str>,
) -> Option<Vec<Value>> {
    let agent = record["agent"].as_str()?;
    let id = record["id"].as_str()?;
    let scoped = |snapshot: &Value| {
        snapshot["agent"] == agent
            && snapshot["project"] == record["project"]
            && snapshot.get("session_id").and_then(Value::as_str)
                == record.get("agentSessionId").and_then(Value::as_str)
    };
    let socket = std::path::Path::new(&crate::profile::context::path_of(call, "hosts"))
        .join(format!("{id}.sock"));
    // A failed refresh on a current host must not resurrect its startup snapshot.
    if let Some(reply) = client::ask(&socket, r#"{"type":"commands"}"#)
        && (reply["ok"] == true || reply["unsure"] == true)
    {
        if !scoped(&reply) {
            return None;
        }
        return reply["commands"].as_array().cloned();
    }
    // Older hosts and agents can still have a catalog in this conversation's journal.
    let journal = session::read_journal(&session::journal_file(call, id))?;
    let started = mode_kept::started_at(record);
    for line in journal.lines().rev() {
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if entry["at"].as_str().is_some_and(|at| at < started) {
            break;
        }
        if let Some(snapshot) = entry.get("catalog") {
            if !scoped(snapshot) {
                break;
            }
            return snapshot["commands"].as_array().cloned();
        }
        if entry.get("sent").is_some() {
            continue;
        }
        let event = &entry["event"];
        if event["id"]
            .as_str()
            .is_some_and(|id| id.starts_with("initialize#"))
        {
            break;
        }
        if let (Some(expected), Some(actual)) = (
            record.get("agentSessionId").and_then(Value::as_str),
            event["session_id"].as_str(),
        ) && expected != actual
        {
            continue;
        }
        if let Some(rows) = offered(agent, event, project) {
            return Some(rows);
        }
    }
    None
}

pub(crate) fn offered(agent: &str, event: &Value, project: Option<&str>) -> Option<Vec<Value>> {
    if agent == "codex" {
        let id = event["id"].as_str()?;
        if !id.starts_with("skills/list#") && !id.starts_with("mesa-commands-") {
            return None;
        }
        let groups = event["result"]["data"].as_array()?;
        let group = groups
            .iter()
            .find(|g| project.is_none_or(|p| g["cwd"].as_str().is_none_or(|cwd| cwd == p)))?;
        return Some(
            group["skills"]
                .as_array()?
                .iter()
                .filter_map(|s| row(s, "skill", true))
                .collect(),
        );
    }
    if agent == "claude"
        && event["type"] == "control_response"
        && event["response"]["subtype"] == "success"
    {
        let commands = event["response"]["response"]["commands"].as_array()?;
        let mut rows = Vec::new();
        let mut aliases = Vec::new();
        for item in commands {
            let Some(c) = row(item, "builtin", false) else {
                continue;
            };
            for alias in item["aliases"].as_array().into_iter().flatten() {
                if let Some(name) = invocation(alias) {
                    let mut alternate = c.clone();
                    alternate["name"] = json!(name);
                    aliases.push(alternate);
                }
            }
            rows.push(c);
        }
        // A real command with this name wins over another command's alias.
        rows.extend(aliases);
        return Some(rows);
    }
    if event["type"] != "system" || event["subtype"] != "init" {
        return None;
    }
    if agent != "antigravity" && event["availableCommands"].is_array() {
        return None;
    }
    let commands = event["availableCommands"]
        .as_array()
        .or_else(|| event["slash_commands"].as_array());
    let skills = event["skills"].as_array();
    if commands.is_none() && skills.is_none() {
        return None;
    }
    let mut rows: Vec<_> = commands
        .into_iter()
        .flatten()
        .filter_map(|c| row(c, "builtin", false))
        .collect();
    for skill in skills
        .into_iter()
        .flatten()
        .filter_map(|c| row(c, "skill", false))
    {
        match rows.iter_mut().find(|c| c["name"] == skill["name"]) {
            Some(command) => command["source"] = json!("skill"),
            None => rows.push(skill),
        }
    }
    Some(rows)
}

/// Claude labels skills in system/init but can omit their source on refresh.
pub(crate) fn keep_skills(commands: &mut [Value], previous: &[Value]) {
    let skills: std::collections::HashSet<_> = previous
        .iter()
        .filter(|c| c["source"] == "skill")
        .filter_map(|c| c["name"].as_str())
        .collect();
    for c in commands {
        if c["source"] == "builtin" && c["name"].as_str().is_some_and(|name| skills.contains(name))
        {
            c["source"] = json!("skill");
        }
    }
}

fn invocation(item: &Value) -> Option<&str> {
    let name = item
        .as_str()
        .or_else(|| item["name"].as_str())?
        .trim()
        .trim_start_matches('/');
    if name.is_empty() || name.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    Some(name)
}

fn row(item: &Value, fallback: &str, dollar: bool) -> Option<Value> {
    if item["enabled"] == false {
        return None;
    }
    let name = invocation(item)?;
    let name = if dollar && !name.starts_with('$') {
        format!("${name}")
    } else {
        name.to_owned()
    };
    let source = match item["source"].as_str() {
        Some(s @ ("project" | "user" | "plugin" | "skill")) => s,
        _ => fallback,
    };
    let hint = item["argumentHint"]
        .as_str()
        .or_else(|| item["input"]["hint"].as_str());
    Some(command(
        name,
        text(&item["description"]),
        hint.map(str::to_owned),
        source,
    ))
}

pub(super) fn merge(
    agent: &str,
    mut local: Map<String, Value>,
    live: Option<Vec<Value>>,
) -> Vec<Value> {
    // SessionControlsPanel handles model and usage without sending a command.
    for (name, c) in &mut local {
        let name = name.as_str();
        if matches!(name, super::MODEL | super::USAGE) || c["source"] == "skill" {
            continue;
        }
        let terminal = match agent {
            "codex" => !HOSTED_COMMANDS.contains(&name),
            "claude" => c["source"] == "builtin" && (live.is_some() || name == super::PERMISSIONS),
            _ => false,
        };
        if terminal {
            c["terminalOnly"] = json!(true);
        }
    }
    let Some(live) = live else {
        return local.into_values().collect();
    };
    let mut rows = Map::new();
    for mut c in live {
        let Some(name) = c["name"].as_str().map(str::to_owned) else {
            continue;
        };
        if rows.contains_key(&name) {
            continue;
        }
        if let Some(existing) = local.get(&name) {
            let custom = existing["source"] != "builtin";
            if custom {
                c["source"] = existing["source"].clone();
            }
            for field in ["description", "argumentHint"] {
                if let Some(value) = existing.get(field)
                    && (custom || text(&c[field]).is_empty())
                {
                    c[field] = value.clone();
                }
            }
        }
        rows.insert(name, c);
    }
    for (name, c) in local {
        if rows.contains_key(&name) {
            continue;
        }
        // An installed plugin or skill can be disabled for this session.
        if c["source"] == "skill" || c["source"] == "plugin" {
            continue;
        }
        rows.insert(name, c);
    }
    rows.into_values().collect()
}
