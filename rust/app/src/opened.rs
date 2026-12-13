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
        "profile rename" => {
            let from = call.one("old")?;
            if Path::new(profile_of(from)?["config"].as_str()?).exists() {
                return None;
            }
            Some(fail(json, "not_found", &format!("no profile {from}")))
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
        // importViews reads the file before anything opens.
        "logs views import" => {
            let file = absolute(call.one("file")?)?;
            if Path::new(&file).exists() {
                return None;
            }
            Some(fail(json, "not_found", &format!("no file {file}")))
        }
        "logs add" | "logs remove" => {
            crate::projects::logs_project(call, call.values.value("project"))?.err()
        }
        "git stash apply" | "git stash pop" | "git stash drop" | "git discard"
            if !given("checkout") =>
        {
            let checkout = match crate::git::opened_checkout(call, call.one("project")?)? {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            if call.name == "git discard" {
                // readGitStatus runs before the paths are picked.
                crate::git::status(checkout)?;
                if given("all") != !call.rest("paths").is_empty() {
                    return None;
                }
                return Some(usage_error(
                    json,
                    "name the paths to discard, or pass --all, not both",
                ));
            }
            if stash_ref(call.one("ref")?) {
                return None;
            }
            Some(usage_error(json, "select a stash ref from git stash list"))
        }
        // resolveCheckout: the root first, then the selected folder, which must be there.
        "worktrees rerun" => {
            let checkout = match crate::git::opened_checkout(call, call.one("project")?)? {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            drop(checkout);
            let selected = call.one("checkout")?;
            if std::fs::canonicalize(selected).is_ok() {
                return None;
            }
            let message = format!("checkout {selected} is unavailable");
            Some(fail(json, "not_found", &message))
        }
        // gitTracking, inside the recorded sync, before the guardrail: a branch with no upstream.
        "git push" | "git pull" if !given("checkout") => {
            let checkout = match crate::git::opened_checkout(call, call.one("project")?)? {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let message = crate::git::tracking(checkout)?.err()?;
            Some(usage_error(json, &message))
        }
        // writeCommitMessage and resolveConflicts refuse before any agent runs.
        "git message" | "git resolve" => {
            let own = |f: &&str| ["json", "profile"].contains(f);
            if !call.values.names().iter().all(own) {
                return None;
            }
            let checkout = match crate::git::opened_checkout(call, call.one("project")?)? {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let path = checkout["path"].as_str()?.to_owned();
            if call.name == "git message" {
                let staged =
                    crate::git::git(&path, &["diff", "--cached", "--name-status"])?.ok()?;
                if !crate::schema::js_trim(&staged).is_empty() {
                    return None;
                }
                let message = format!("nothing is staged in {path}; stage a change first");
                return Some(usage_error(json, &message));
            }
            let status = crate::git::status(checkout)?;
            if status["changes"]
                .as_array()?
                .iter()
                .any(|c| c["conflicted"] == true)
            {
                return None;
            }
            Some(usage_error(
                json,
                &format!("no file is conflicted in {path}"),
            ))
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

/// `/^stash@\{\d+\}$/`, a ref from git stash list.
fn stash_ref(r: &str) -> bool {
    r.strip_prefix("stash@{")
        .and_then(|rest| rest.strip_suffix('}'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::{absolute, stash_ref, uuid};

    #[test]
    fn ids_and_refs_as_core_reads_them() {
        assert!(uuid("36c173f2-803e-4845-bd97-a032b37c6d6d"));
        assert!(!uuid("36C173F2-803e-4845-bd97-a032b37c6d6d"));
        assert!(!uuid("x"));
        assert!(stash_ref("stash@{0}"));
        assert!(stash_ref("stash@{12}"));
        assert!(!stash_ref("stash@{}"));
        assert!(!stash_ref("x"));
        assert_eq!(absolute("/a/./b/../c/").as_deref(), Some("/a/c"));
        assert_eq!(absolute("/..").as_deref(), Some("/"));
    }
}
