//! sessions/tmux/leftovers.ts: the tmux servers left by deleted profiles (`leftoverServers`) and
//! `stopLeftoverServers`, which `mesa doctor --fix` runs.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::sessions::window::tmux::Listed;

/// A server active this recently may be another home's live work.
const IN_USE_MS: i64 = 60 * 60_000;

/// `socketFolder`: `$TMUX_TMPDIR` or /tmp, then `tmux-<uid>`; none when `id` fails.
fn folder() -> Option<Option<PathBuf>> {
    let id = crate::shared::process::run("id", &["-u"], 2)?;
    if !id.ok {
        return Some(None);
    }
    let tmpdir = std::env::var("TMUX_TMPDIR")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/tmp".into());
    Some(Some(
        Path::new(&tmpdir).join(format!("tmux-{}", id.stdout.trim())),
    ))
}

fn is_socket(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket())
}

/// `leftoverServers`: each `mesa-<profile>` socket with no profile folder, name order, with its
/// live windows and `inUse` (active within the hour, or tmux did not say what it holds).
pub fn servers(home: &str) -> Option<Vec<Value>> {
    let Some(folder) = folder()?.filter(|f| f.exists()) else {
        return Some(Vec::new());
    };
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .ok()?
        .map(|e| e.ok()?.file_name().into_string().ok())
        .collect::<Option<_>>()?;
    names.sort();
    let since = crate::shared::state::iso(crate::shared::state::now_ms() - IN_USE_MS);
    let mut found = Vec::new();
    for name in names {
        let Some(profile) = name.strip_prefix("mesa-").filter(|p| !p.is_empty()) else {
            continue;
        };
        let socket = folder.join(&name);
        if Path::new(home).join(".mesa").join(profile).exists() || !is_socket(&socket) {
            continue;
        }
        // listWindows' failure (tmux missing, hung or refusing) leaves it unknown: in use.
        // shortcut: a row whose numbers parse_window refuses also reads as unknown, where core
        // parses it to NaN; tmux always prints them as digits.
        let rows = match crate::sessions::window::tmux::list_windows(&name, None) {
            Some(Listed::Rows(rows)) => Some(rows),
            _ => None,
        };
        let live = |w: &&Value| w["dead"] != true;
        let windows = rows.as_ref().map_or(0, |r| r.iter().filter(live).count());
        let active = rows.as_ref().is_some_and(|r| {
            r.iter()
                .filter(live)
                .any(|w| w["activity"].as_str().is_some_and(|a| a > since.as_str()))
        });
        found.push(json!({
            "profile": profile,
            "socket": socket.to_str()?,
            "windows": windows,
            "inUse": rows.is_none() || active,
        }));
    }
    Some(found)
}

/// `stopLeftoverServers`: each server not in use stopped and a socket it leaves removed; one
/// in use, or one that will not stop, left as it was. What it stopped.
pub fn stop(home: &str) -> Option<Vec<Value>> {
    let mut stopped = Vec::new();
    for server in servers(home)? {
        if server["inUse"] == true {
            continue;
        }
        let socket = PathBuf::from(server["socket"].as_str()?);
        let name = format!("mesa-{}", server["profile"].as_str()?);
        // killServer: none running is already the goal; any other failure keeps the socket.
        let crate::sessions::window::tmux::Called::Ran(ran) =
            crate::sessions::window::tmux::call(&name, &["kill-server"])
        else {
            continue;
        };
        if !ran.ok
            && !ran
                .detail()
                .is_some_and(crate::sessions::window::tmux::nothing_there)
        {
            continue;
        }
        if is_socket(&socket) {
            let _ = std::fs::remove_file(&socket);
        }
        stopped.push(server);
    }
    Some(stopped)
}

/// doctor.ts `leftoverServersCheck`.
pub fn check(found: &[Value]) -> Option<Value> {
    let name = "tmux servers";
    if found.is_empty() {
        return Some(json!({"name": name, "ok": true, "hint": ""}));
    }
    let each: Vec<String> = found
        .iter()
        .map(|s| {
            let base = Path::new(s["socket"].as_str()?)
                .file_name()?
                .to_str()?
                .to_owned();
            let state = if s["inUse"] == true {
                " (in use within the hour, left alone)".to_owned()
            } else if s["windows"].as_u64()? > 0 {
                format!(" ({} windows)", s["windows"])
            } else {
                String::new()
            };
            Some(base + &state)
        })
        .collect::<Option<_>>()?;
    let hint = format!(
        "{} left by profiles that no longer exist: {}. mesa doctor --fix stops them",
        found.len(),
        each.join(", ")
    );
    Some(json!({"name": name, "ok": false, "hint": hint, "stoppable": true}))
}
