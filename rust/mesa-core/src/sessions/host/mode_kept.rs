//! The mode a session starts in again, in either view: the one its agent was in last.

use std::path::Path;

use serde_json::{Map, Value};

use crate::agents::permission_modes::KEPT_MODES;
use crate::cli::dispatch::Call;

/// How much of the event log is read for the newest mode.
const EVENT_BYTES: u64 = 64 * 1024;
/// How many lines at the end of the screen may hold Claude Code's footer.
const FOOTER: usize = 6;

/// The mode the session of `record` starts in next (`agentMode`): its Chat's now, or the one its
/// terminal was in, as the two views start in different ones when nothing is said. None for Codex,
/// a Claude Code session whose mode is its bot's or a share's, and one that skips its checks.
pub(crate) fn mode_kept(call: &Call, record: &Map<String, Value>) -> Option<String> {
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    let agent = text("agent")?;
    let set_for_it = agent == "claude"
        && (text("permissionMode").is_some() || record.get("background").is_some());
    if !["claude", "antigravity"].contains(&agent) || set_for_it {
        return None;
    }
    let id = text("id")?;
    let mode = if text("view") == Some("structured") {
        let controls = super::controls::session_controls(call, id).ok()?;
        // Every Claude Code takes `default` for the mode only newer ones call `manual`.
        match controls.get("mode")?.as_str()? {
            "manual" => "default".to_owned(),
            mode => mode.to_owned(),
        }
    } else {
        let seen = match agent {
            "claude" => in_terminal(call, record, id),
            _ => None,
        };
        seen.or(text("agentMode").map(str::to_owned))?
    };
    KEPT_MODES.contains(&mode.as_str()).then_some(mode)
}

/// The mode a Claude Code in a terminal is in: what its screen says while it runs, as a mode picked
/// there is in no hook until the next prompt. Once it is gone, the one Mesa kept as it ended it
/// (`keep_from_screen`), else, when it went by itself, the one its hooks named last.
fn in_terminal(call: &Call, record: &Map<String, Value>, id: &str) -> Option<String> {
    let r = Value::Object(record.clone());
    // First, as the screen of an agent on its way out may name no mode any more.
    let ended_by_mesa =
        !r["sleeping"].is_null() || !r["endedAt"].is_null() && r["lastState"]["source"] == "mesa";
    if ended_by_mesa && !r["agentMode"].is_null() {
        return None;
    }
    if crate::sessions::window::tmux::find_window(call, &r)?.is_some_and(|p| p["dead"] != true) {
        let socket = crate::sessions::window::tmux::socket(call)?;
        let target = (
            r["tmux"]["session"].as_str()?,
            r["tmux"]["window"].as_str()?,
        );
        let screen = crate::sessions::answer::pending::capture(&socket, target, FOOTER);
        return Some(on_screen(&screen.unwrap_or_default()).to_owned());
    }
    let since = started_at(record);
    let dir = crate::profile::context::path_of(call, "events");
    crate::hooks::events::read_tail(Path::new(&dir), id, Some(EVENT_BYTES))?
        .iter()
        .rev()
        .filter(|e| e["at"].as_str() > Some(since) && crate::hooks::events::parent(e))
        .find_map(|e| {
            let mode = e.get("payload")?.get("permission_mode")?;
            Some(mode.as_str()?.to_owned())
        })
}

/// Keeps the mode of the Claude Code in `record`'s terminal, which Mesa is about to end, or finds
/// gone as it does.
pub(crate) fn keep_from_screen(call: &Call, record: &Map<String, Value>) {
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    if text("agent") != Some("claude") || text("view") == Some("structured") {
        return;
    }
    if let Some((id, mode)) = text("id").zip(mode_kept(call, record)) {
        let dir = crate::profile::context::path_of(call, "sessions");
        crate::sessions::record::store::edit(Path::new(&dir), id, |current| {
            current.insert("agentMode".into(), mode.clone().into());
            true
        });
    }
}

/// The mode the end of Claude Code's `screen` names; the one that asks when it names none, so what
/// is not read never lets it do more.
fn on_screen(screen: &str) -> &'static str {
    const NAMED: [(&str, &str); 4] = [
        ("auto mode on", "auto"),
        ("accept edits on", "acceptEdits"),
        ("plan mode on", "plan"),
        ("bypass permissions on", "bypassPermissions"),
    ];
    let named = |line: &str| {
        // A symbol comes before the words, and it is not the one before what the person types.
        let line = line.trim_start();
        if line.starts_with(|c: char| c.is_alphanumeric() || c == '>' || c == '❯') {
            return None;
        }
        let words = line.trim_start_matches(|c: char| !c.is_alphanumeric());
        NAMED.iter().find(|(said, _)| words.starts_with(said))
    };
    screen
        .lines()
        .rev()
        .find_map(named)
        .map_or("default", |(_, mode)| mode)
}

/// When the agent of `record` was last started in place, by a switch or a wake; empty when it never
/// was. What was said of its mode before that is another start's.
pub(super) fn started_at(record: &Map<String, Value>) -> &str {
    record
        .get("events")
        .and_then(Value::as_array)
        .and_then(|events| {
            events
                .iter()
                .rfind(|e| e["type"] == "switched" || e["type"] == "woke")
        })
        .and_then(|e| e["at"].as_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::on_screen;

    #[test]
    fn the_screen_names_its_mode_or_it_is_the_one_that_asks() {
        let screen = "> say auto mode on\n────\n  ⏵⏵ accept edits on (shift+tab to cycle)";
        assert_eq!(on_screen(screen), "acceptEdits");
        assert_eq!(on_screen("  ⏵⏵ auto mode on · esc to interrupt"), "auto");
        assert_eq!(on_screen("  ? for shortcuts\nturn auto mode on"), "default");
        let draft = "❯ auto mode on breaks\n  auto mode on again\n────\n  ? for shortcuts";
        assert_eq!(on_screen(draft), "default");
    }
}
