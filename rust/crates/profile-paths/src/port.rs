//! The Rust port of `src/profile/paths.ts`: where a profile keeps its files.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

/// Node's posix `path.join`: the non-empty parts joined with `/`, then normalized; `.` when
/// nothing is left.
fn join(parts: &[&str]) -> String {
    let joined = parts
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("/");
    if joined.is_empty() {
        return ".".to_owned();
    }
    normalize(&joined)
}

/// Node's posix `path.normalize` of a non-empty path.
fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let trailing = path.ends_with('/');
    let mut kept: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if kept.last().is_some_and(|last| *last != "..") {
                    kept.pop();
                } else if !absolute {
                    kept.push("..");
                }
            }
            name => kept.push(name),
        }
    }
    let mut out = kept.join("/");
    if out.is_empty() && !absolute {
        out.push('.');
    }
    if !out.is_empty() && trailing {
        out.push('/');
    }
    if absolute { format!("/{out}") } else { out }
}

/// Port of `profilesDir` (`src/profile/paths.ts:105`).
pub fn profiles_dir(home: String) -> Result<String, String> {
    Ok(join(&[&home, ".mesa"]))
}

/// Port of `resolveProfileName` (`src/profile/paths.ts:108`): the --profile flag wins over
/// MESA_PROFILE, which wins over `default`.
pub fn resolve_profile_name(flag: Option<String>, env: Value) -> Result<String, String> {
    if let Some(flag) = flag {
        return Ok(flag);
    }
    match env.get("MESA_PROFILE") {
        Some(Value::String(name)) => Ok(name.clone()),
        _ => Ok("default".to_owned()),
    }
}

/// Port of `fitsUnixSocket` (`src/profile/paths.ts:114`): 104 bytes with its NUL on macOS.
pub fn fits_unix_socket(path: String) -> Result<bool, String> {
    Ok(path.len() <= 103)
}

/// Port of `appProfileFile` (`src/profile/paths.ts:120`).
pub fn app_profile_file(home: String) -> Result<String, String> {
    Ok(join(&[&profiles_dir(home)?, ".app-profile"]))
}

/// Port of `tmuxSocketOf` (`src/profile/paths.ts:123`).
pub fn tmux_socket_of(profile: String) -> Result<String, String> {
    Ok(format!("mesa-{profile}"))
}

/// Port of `profileOfTmuxSocket` (`src/profile/paths.ts:124`).
pub fn profile_of_tmux_socket(socket: String) -> Result<Value, String> {
    Ok(match socket.strip_prefix("mesa-") {
        Some(rest) if !rest.is_empty() => Value::String(rest.to_owned()),
        _ => crate::js::undefined(),
    })
}

/// Port of `profilePaths` (`src/profile/paths.ts:129`), every key in the original's order.
pub fn profile_paths(home: String, profile: String) -> Result<Value, String> {
    let root = join(&[&profiles_dir(home)?, &profile]);
    let at = |parts: &[&str]| {
        let mut all = vec![root.as_str()];
        all.extend_from_slice(parts);
        Value::String(join(&all))
    };
    let mut paths = Map::new();
    paths.insert("root".into(), Value::String(root.clone()));
    for (key, parts) in [
        ("config", &["config.yaml"][..]),
        ("registry", &["registry.yaml"]),
        ("sessions", &["sessions"]),
        ("events", &["sessions", "events"]),
        ("listing", &["sessions", "listing.json"]),
        ("lineCounts", &["sessions", "line-counts.json"]),
        ("fetches", &["sessions", "fetches.json"]),
        ("logs", &["sessions", "logs"]),
        ("serverLogs", &["logs"]),
        ("journals", &["sessions", "journals"]),
        ("hosts", &["hosts"]),
        ("commandSocket", &["run", "serve.sock"]),
        ("runs", &["sessions", "runs"]),
        ("generalRuns", &["sessions", "general-runs"]),
        ("cloudAsks", &["cloud-asks.json"]),
        ("cloudDeploys", &["cloud-deploys.json"]),
        ("checks", &["checks"]),
        ("costs", &["sessions", "costs"]),
        ("decisions", &["sessions", "decisions"]),
        ("decisionLog", &["decision-log"]),
        ("attachScripts", &["attach"]),
        ("bin", &["bin"]),
        ("worktrees", &["worktrees"]),
        ("worktreeSizes", &["worktree-sizes.json"]),
        ("checkouts", &["checkouts"]),
        ("handoffs", &["handoffs"]),
        ("usage", &["usage.json"]),
        ("notifications", &["notifications.json"]),
        ("prs", &["prs"]),
        ("prVoice", &["prs", "voice.md"]),
        ("prEvents", &["pr-events.json"]),
        ("prBranches", &["pr-branches.json"]),
        ("reviewNotes", &["review-notes"]),
        ("reports", &["reports.json"]),
        ("tasks", &["tasks.json"]),
        ("placements", &["placements.json"]),
        ("prompts", &["prompts.json"]),
        ("automations", &["automations.yaml"]),
        ("automationState", &["automation-state.yaml"]),
        ("tickets", &["tickets.yaml"]),
        ("pendingImportNotes", &["pending-import-notes.yaml"]),
        ("importProgress", &["import-progress"]),
        ("backups", &["backups"]),
    ] {
        paths.insert(key.into(), at(parts));
    }
    paths.insert("tmuxSocket".into(), Value::String(tmux_socket_of(profile)?));
    Ok(Value::Object(paths))
}
