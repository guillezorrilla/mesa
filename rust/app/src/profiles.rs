//! `profile list` (profilesService's list): every initialised profile under ~/.mesa, by name,
//! with its vault, projects, live windows, last use, and whether it is this one or the app's.

use std::path::Path;
use std::process::ExitCode;
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let dir = Path::new(&home).join(".mesa");
    let current = crate::profile::name(call)?;
    // appProfile: the file's text trimmed, when there is one.
    let app_file = dir.join(".app-profile");
    let app = if app_file.exists() {
        crate::schema::js_trim(&String::from_utf8(std::fs::read(&app_file).ok()?).ok()?).to_string()
    } else {
        "default".to_string()
    };
    let mut names = Vec::new();
    if dir.exists() {
        for entry in std::fs::read_dir(&dir).ok()? {
            let name = entry.ok()?.file_name().into_string().ok()?;
            let valid = (1..=64).contains(&name.len())
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
            if valid && Path::new(paths(&home, &name)?["config"].as_str()?).exists() {
                names.push(name);
            }
        }
    }
    names.sort();
    let mut rows = Vec::new();
    for name in names {
        let paths = paths(&home, &name)?;
        let file = |key: &str| paths[key].as_str().map(Path::new);
        let vault = match crate::config::load(file("config")?)? {
            Some(config) => config["vault"].clone(),
            None => Value::Null,
        };
        let projects = crate::projects::registry(file("registry")?)?.len();
        let changed = ["sessions", "config"]
            .iter()
            .map(|key| {
                let meta = std::fs::metadata(file(key)?).ok()?;
                Some(
                    meta.modified()
                        .ok()?
                        .duration_since(UNIX_EPOCH)
                        .ok()?
                        .as_millis() as i64,
                )
            })
            .map(|ms| ms.unwrap_or(0))
            .max()?;
        rows.push(json!({
            "name": name,
            "dir": paths["root"],
            "vault": vault,
            "projects": projects,
            "liveSessions": live_sessions(&name)?,
            "lastUsed": crate::state::iso(changed),
            "current": name == current,
            "app": name == app,
        }));
    }
    let text = rows
        .iter()
        .map(|row| {
            let mut cells = vec![
                format!(
                    "{} {}",
                    if row["current"] == true { '*' } else { ' ' },
                    row["name"].as_str().unwrap_or_default()
                ),
                row["vault"]
                    .as_str()
                    .unwrap_or("(config does not read)")
                    .to_string(),
                format!("{} projects", row["projects"]),
                format!("{} live", row["liveSessions"]),
            ];
            if row["app"] == true {
                cells.push("opens in the app".to_string());
            }
            cells.join("  ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(say_data(call.json, &Value::Array(rows), &text))
}

fn paths(home: &str, name: &str) -> Option<Value> {
    profile_paths::port::profile_paths(home.to_string(), name.to_string()).ok()
}

/// Its windows still running; no tmux, no sessions. A listing Rust cannot read goes to the original.
fn live_sessions(name: &str) -> Option<usize> {
    let socket = format!("mesa-{name}");
    Some(match crate::tmux::list_windows(&socket, None)? {
        crate::tmux::Listed::Missing => 0,
        crate::tmux::Listed::Rows(rows) => rows.iter().filter(|w| w["dead"] != true).count(),
    })
}
