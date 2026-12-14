//! The usage and lookup errors core gives right after it opens what a command works on: the
//! profile's config, a profile folder, or a project's checkout. Anything past them goes to the
//! original.

use std::path::Path;
use std::process::ExitCode;

use crate::dispatch::Call;
use crate::output::{fail, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let given = |flag: &str| call.values.given(flag);
    let json = call.json;
    match call.name.as_str() {
        "profile create" => {
            let name = call.one("name")?;
            if Path::new(profile_of(name)?["root"].as_str()?).exists() {
                return Some(usage_error(json, &format!("profile {name} already exists")));
            }
            let vault = call.values.value("vault").is_some_and(|v| !v.is_empty());
            if vault == given("new-vault") {
                return Some(usage_error(
                    json,
                    "choose a vault: --vault <path> or --new-vault",
                ));
            }
            None
        }
        "projects update" | "adopt" | "grid save" | "grid remove" => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let message = match call.name.as_str() {
                "projects update"
                    if !["label", "pinned", "hidden", "move", "session-order"]
                        .iter()
                        .any(|f| given(f)) =>
                {
                    "set a label, pin, hide, move, or session order".to_owned()
                }
                "adopt" if !uuid(call.one("agentSessionId")?) => format!(
                    "{} is not a native session id (a lowercase UUID)",
                    call.one("agentSessionId")?
                ),
                "adopt" => {
                    let config = crate::config::open(call)?.ok()?;
                    return crate::adopt::answer(call, config);
                }
                "grid save" => {
                    let name = crate::schema::js_trim(call.one("name")?);
                    if name.is_empty() || name.encode_utf16().count() > 60 {
                        "grid group name must be 1 to 60 characters".to_owned()
                    } else if call.rest("sessions").is_empty() {
                        "grid group needs a session".to_owned()
                    } else {
                        return None;
                    }
                }
                // config.rs opens a config only while grid.groups is empty.
                "grid remove" => {
                    let name = call.one("name")?;
                    return Some(fail(json, "not_found", &format!("no grid group {name}")));
                }
                _ => return None,
            };
            Some(usage_error(json, &message))
        }
        "projects discover" => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            not_a_folder(call, call.one("path")?)
        }
        _ => None,
    }
}

/// `pathsOf(profileName(name))`; `None` (the original's usage error) for a name outside
/// `/^[A-Za-z0-9_-]{1,64}$/`.
fn profile_of(name: &str) -> Option<serde_json::Value> {
    let valid = (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !valid {
        return None;
    }
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    profile_paths::port::profile_paths(home, name.to_owned()).ok()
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
