//! `mesa hook tmux <event> <project> <window>`, run by the pane-died hook Mesa sets on its tmux
//! server (sessions/end/end-signals.ts `tmuxEvent` over end/pane-died.ts `recordPaneDied`).

use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    // Any other event is not Mesa's: exit 0, recorded nothing.
    if call.one("event")? != "pane-died" {
        let data = json!({"recorded": false, "session": null});
        return Some(say_data(call.json, &data, ""));
    }
    None
}
