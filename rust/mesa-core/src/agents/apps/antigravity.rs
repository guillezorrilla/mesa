//! Antigravity's apps: the MCP servers of the person's files, of their plugins, and of the folder it works in. It
//! takes no setting against one, so a session that is kept from some is started with a folder of its own
//! (agents/antigravity/own.rs), which cannot leave out those of the folder it works in.

use std::path::Path;

use serde_json::Value;

use super::{App, Listed, Origin, key, names, upward};
use crate::cli::output::Failure;

pub(super) fn listed(folders: &[&str]) -> Listed {
    let mut found = Listed::default();
    let home = crate::profile::context::home();
    let own = Path::new(&home).join(".gemini/config");
    file(&mut found, &own, Origin::User);
    plugins(&mut found, &own, Origin::Plugin);
    for dir in upward(folders).iter().map(|dir| dir.join(".agents")) {
        file(&mut found, &dir, Origin::Project);
        plugins(&mut found, &dir, Origin::Project);
    }
    found
}

fn file(found: &mut Listed, folder: &Path, origin: Origin) {
    let servers = found.json(&folder.join("mcp_config.json"))["mcpServers"].take();
    found.servers(&servers, origin);
}

fn plugins(found: &mut Listed, folder: &Path, origin: Origin) {
    let all = std::fs::read_dir(folder.join("plugins"));
    let mut all: Vec<_> = all
        .into_iter()
        .flatten()
        .flatten()
        .map(|p| p.path())
        .collect();
    all.sort();
    for plugin in all {
        file(found, &plugin, origin);
    }
}

/// Why `app` cannot be kept from a session, when it cannot.
pub(super) fn fixed(app: &App) -> Option<String> {
    (app.origin == Origin::Project).then(|| {
        format!(
            "{} is in the project's own .agents folder, and Antigravity starts what is there whatever Mesa tells it",
            app.name
        )
    })
}

/// Refused when one of `off` cannot be left out, or a file does not read, as it could name one.
pub(super) fn checked(folders: &[&str], off: &[Value]) -> Result<(), Failure> {
    let found = listed(folders);
    if let Some(problem) = found.problem {
        let message = format!("its apps cannot be turned off: {}", problem.message);
        return Err(Failure::new(problem.code, message));
    }
    let keys: Vec<String> = names(off).map(key).collect();
    let mut off = found
        .apps
        .iter()
        .filter(|app| keys.contains(&key(&app.name)));
    match off.find_map(fixed) {
        Some(why) => {
            let message = format!("{why}: turn it on for the bot, or use claude or codex");
            Err(Failure::new("agent_unavailable", message))
        }
        None => match crate::agents::permission_modes::no_own_folder() {
            Some(why) => Err(Failure::new("agent_unavailable", why)),
            None => Ok(()),
        },
    }
}
