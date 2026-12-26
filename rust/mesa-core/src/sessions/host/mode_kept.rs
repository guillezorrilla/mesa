//! The mode a session starts in again, in either view: the one its agent was in last.

use std::path::Path;

use serde_json::{Map, Value};

use crate::agents::permission_modes::{
    ANTIGRAVITY_MODES, CODEX_PRESETS, KEPT_MODES, record_defaults,
};
use crate::cli::dispatch::Call;

/// How much of the event log is read for the newest mode.
const EVENT_BYTES: u64 = 64 * 1024;
/// How many lines at the end of the screen may hold Claude Code's footer.
const FOOTER: usize = 6;

/// The active permission mode. Codex's Plan setting is independent of its approval preset.
pub(crate) fn mode_kept(call: &Call, record: &Map<String, Value>) -> Option<String> {
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    let agent = text("agent")?;
    let id = text("id")?;
    if record.contains_key("background") || text("permissionMode").is_some() {
        return None;
    }
    let saved = text("agentMode");
    let chat = text("view") == Some("structured");
    let mode = if chat {
        let controls = super::controls::session_controls(call, id).ok();
        let mode = controls.as_ref().and_then(|c| c.get("mode")?.as_str());
        match (agent, mode) {
            ("claude", Some("manual")) => "default",
            ("codex", Some("plan")) => {
                saved.or_else(|| controls.as_ref()?.get("defaultMode")?.as_str())?
            }
            ("antigravity", None) => saved.unwrap_or("default"),
            _ => mode.or(saved)?,
        }
        .to_owned()
    } else if agent == "claude" {
        in_terminal(call, record, id).or_else(|| saved.map(str::to_owned))?
    } else {
        let config = crate::profile::config::opened(call).ok()?;
        let defaults = record_defaults(&config["agents"], record);
        let own = &defaults[agent];
        match agent {
            "antigravity" if own["skipPermissions"] != true => {
                let fallback = text("mode").or(own["mode"].as_str()).unwrap_or("auto");
                let seen = in_terminal(call, record, id);
                // A footer must never widen an explicit restriction.
                seen.filter(|m| {
                    crate::profile::managed::agents::freedom(m)
                        <= crate::profile::managed::agents::freedom(fallback)
                })
                .unwrap_or_else(|| fallback.to_owned())
            }
            "codex" => crate::agents::permission_modes::codex_preset(own)?.to_owned(),
            _ => return None,
        }
    };
    let valid = match agent {
        "codex" => CODEX_PRESETS.iter().any(|p| p.0 == mode),
        "antigravity" => ANTIGRAVITY_MODES.contains(&mode.as_str()),
        "claude" => KEPT_MODES.contains(&mode.as_str()),
        _ => false,
    };
    valid.then_some(mode)
}

/// Read the footer before stopping the agent. Only Claude Code also names the mode in its hooks.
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
        if r["agent"] == "antigravity" {
            return antigravity_footer(&screen.ok()?).map(str::to_owned);
        }
        return Some(on_screen(&screen.unwrap_or_default()).to_owned());
    }
    if r["agent"] != "claude" {
        return None;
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

fn antigravity_footer(screen: &str) -> Option<&'static str> {
    let line = screen.lines().rfind(|line| !line.trim().is_empty())?.trim();
    let words = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    for (label, mode) in [
        ("Plan mode: research & plan only", "plan"),
        (
            "Accept-edits mode: file edits auto-approved",
            "accept-edits",
        ),
        ("Auto mode: edits & safe commands auto-approved", "auto"),
    ] {
        if words.starts_with(label) && line.contains("(shift+tab to cycle)") {
            return Some(mode);
        }
    }
    line.starts_with("? for shortcuts").then_some("default")
}

/// Keep the mode before Mesa closes a terminal.
pub(crate) fn keep_from_screen(call: &Call, record: &Map<String, Value>) {
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    if text("view") == Some("structured") {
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
pub(crate) fn started_at(record: &Map<String, Value>) -> &str {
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
