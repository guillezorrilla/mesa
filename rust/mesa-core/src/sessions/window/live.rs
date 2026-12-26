//! The window of a session that runs: what a command that looks at its pane starts from.

use std::path::Path;

use serde_json::Value;

use super::tmux;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub struct LiveWindow {
    socket: String,
    session: String,
    window: String,
}

impl LiveWindow {
    /// Session `id`'s window; a failure when its record does not read, tmux does not answer, or it
    /// has ended.
    pub fn of(call: &Call, id: &str) -> Result<LiveWindow, Failure> {
        let dir = crate::profile::context::path_of(call, "sessions");
        let dir = Path::new(&dir);
        let record = crate::sessions::record::store::get(dir, id)
            .ok_or_else(|| crate::cli::commands::unreadable(dir, id))?;
        let record = Value::Object(record);
        let pane = tmux::found_window(call, &record)?;
        if record.get("endedAt").is_some() || pane.is_none_or(|pane| pane["dead"] == true) {
            return Err(crate::sessions::record::store::ended());
        }
        let name = |key: &str| record["tmux"][key].as_str().unwrap_or_default().to_owned();
        Ok(LiveWindow {
            socket: tmux::socket_name(call),
            session: name("session"),
            window: name("window"),
        })
    }

    /// What tmux's `command` on the window prints.
    pub fn run(&self, command: &str, rest: &[&str]) -> Result<String, Failure> {
        let target = (self.session.as_str(), self.window.as_str());
        Ok(tmux::on_window(&self.socket, target, command, rest)?)
    }
}
