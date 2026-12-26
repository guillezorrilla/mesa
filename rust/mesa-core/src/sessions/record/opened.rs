//! The commands that open the profile's config, then work on what it holds: `mesa adopt`'s id
//! check (sessions/start/adopt.rs past it), the app grid's named groups (sessions/window/grid-groups.ts, kept as
//! the config value `grid.groups`), and `mesa projects discover` (projects/discover.ts).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::profile::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    match call.name.as_str() {
        "adopt" => {
            let id = call.one("agentSessionId")?;
            if !uuid(id) {
                let message = format!("{id} is not a native session id (a lowercase UUID)");
                return Some(usage_error(json, &message));
            }
            crate::sessions::start::adopt::answer(call, config)
        }
        "grid" => {
            let groups = config["grid"]["groups"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let text = groups
                .iter()
                .map(|g| {
                    let sessions: Vec<&str> = g["sessions"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    format!(
                        "{}  {}  {}",
                        g["name"].as_str().unwrap_or_default(),
                        g["project"].as_str().unwrap_or("all projects"),
                        sessions.join(" ")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let text = if text.is_empty() {
                "no grid groups".to_owned()
            } else {
                text
            };
            Some(say_data(json, &json!(groups), &text))
        }
        "grid save" | "grid remove" => {
            let groups = config["grid"]["groups"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let name = call.one("name")?;
            let groups = match call.name.as_str() {
                "grid save" => {
                    // saveGridGroup: the same name, in any case, updates that group.
                    let trimmed = crate::shared::formats::schema::js_trim(name);
                    if trimmed.is_empty() || trimmed.encode_utf16().count() > 60 {
                        let message = "grid group name must be 1 to 60 characters";
                        return Some(usage_error(json, message));
                    }
                    let mut sessions: Vec<&String> = Vec::new();
                    for id in call.rest("sessions") {
                        if !sessions.contains(&id) {
                            sessions.push(id);
                        }
                    }
                    if sessions.is_empty() {
                        return Some(usage_error(json, "grid group needs a session"));
                    }
                    let mut group = json!({"name": trimmed});
                    if let Some(project) = call.values.value("project") {
                        group["project"] = json!(project);
                    }
                    group["sessions"] = json!(sessions);
                    let lower = trimmed.to_lowercase();
                    let mut groups = groups;
                    match groups.iter().position(|g| {
                        g["name"]
                            .as_str()
                            .is_some_and(|n| n.to_lowercase() == lower)
                    }) {
                        Some(at) => groups[at] = group,
                        None => groups.push(group),
                    }
                    groups
                }
                _ => {
                    let kept: Vec<Value> = groups
                        .iter()
                        .filter(|g| g["name"] != name)
                        .cloned()
                        .collect();
                    if kept.len() == groups.len() {
                        return Some(fail(json, "not_found", &format!("no grid group {name}")));
                    }
                    kept
                }
            };
            if let Err(code) = crate::profile::config_set::set(call, "grid.groups", json!(groups)) {
                return Some(code);
            }
            let done = if call.name == "grid save" {
                "saved"
            } else {
                "removed"
            };
            let data = json!({"groups": groups, "receipt": null});
            Some(say_data(json, &data, &format!("{done} grid group {name}")))
        }
        "projects discover" => discover(call, call.one("path")?),
        _ => None,
    }
}

/// `discoverProjects`: a bounded scan below `root`, at most 500 folders three levels down and
/// 100 projects, each a folder holding mesa.yaml or `.git`.
fn discover(call: &Call, root: &str) -> Option<ExitCode> {
    let json = call.json;
    if let Some(code) = not_a_folder(call, root) {
        return Some(code);
    }
    let start = std::fs::canonicalize(absolute(root)?)
        .ok()?
        .to_str()?
        .to_owned();
    let registry = match crate::projects::registry::registry_read(Path::new(
        &crate::profile::context::path(call, "registry")?,
    )) {
        Ok(registry) => registry,
        Err(failure) => return Some(failure.answer(json)),
    };
    let registered: Vec<&str> = registry.iter().filter_map(|e| e["path"].as_str()).collect();
    let mut pending = std::collections::VecDeque::from([(start, 0)]);
    let mut found: Vec<Value> = Vec::new();
    let mut visited = 0;
    while visited < 500 && found.len() < 100 {
        let Some((path, depth)) = pending.pop_front() else {
            break;
        };
        visited += 1;
        if let Some(mut candidate) = crate::projects::folder::candidate(&path) {
            candidate["registered"] = json!(registered.contains(&path.as_str()));
            found.push(candidate);
            continue;
        }
        if depth == 3 {
            continue;
        }
        let Ok(children) = std::fs::read_dir(&path) else {
            let message = format!("EACCES: permission denied, scandir '{path}'");
            return Some(fail(json, "internal", &message));
        };
        for child in children.flatten() {
            let name = child.file_name().to_string_lossy().into_owned();
            let directory = child.file_type().is_ok_and(|t| t.is_dir());
            if !directory || name.starts_with('.') || name == "node_modules" {
                continue;
            }
            if visited + pending.len() >= 500 {
                break;
            }
            pending.push_back((format!("{path}/{name}"), depth + 1));
        }
    }
    let text = if found.is_empty() {
        "no projects found".to_owned()
    } else {
        let rows: Vec<Vec<&str>> = found
            .iter()
            .map(|r| {
                vec![
                    r["name"].as_str().unwrap_or_default(),
                    r["path"].as_str().unwrap_or_default(),
                    if r["registered"] == true {
                        "(registered)"
                    } else {
                        ""
                    },
                ]
            })
            .collect();
        crate::cli::columns::columns(&rows).join("\n")
    };
    Some(say_data(json, &json!(found), &text))
}

/// `ctx.absolute(path)`: node's `path.resolve(process.cwd(), path)`.
pub fn absolute(path: &str) -> Option<String> {
    let cwd = std::env::current_dir().ok()?;
    let joined = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("{}/{path}", cwd.to_str()?)
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

/// `discoverProjects`' first check: `root`, made absolute, must be a folder.
pub fn not_a_folder(call: &Call, root: &str) -> Option<ExitCode> {
    let root = absolute(root)?;
    if Path::new(&root).is_dir() {
        return None;
    }
    Some(fail(
        call.json,
        "not_found",
        &format!("{root} is not a folder"),
    ))
}

/// `UUID` in core's sessions/start/adopt.ts: a lowercase 8-4-4-4-12 hex id.
fn uuid(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12])
        && parts.iter().all(|p| {
            p.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
}

#[cfg(test)]
mod tests {
    use super::{absolute, uuid};

    #[test]
    fn ids_and_refs_as_core_reads_them() {
        assert!(uuid("36c173f2-803e-4845-bd97-a032b37c6d6d"));
        assert!(!uuid("36C173F2-803e-4845-bd97-a032b37c6d6d"));
        assert!(!uuid("x"));
        assert_eq!(absolute("/a/./b/../c/").as_deref(), Some("/a/c"));
        assert_eq!(absolute("/..").as_deref(), Some("/"));
    }
}
