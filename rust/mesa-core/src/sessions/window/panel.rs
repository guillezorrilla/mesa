//! `mesa panel` (sessions/window/panel.ts `sessionPanel` over screen-chrome.ts): what a slash
//! command sent to a session shows in its pane now, its colours kept, the agent's chrome dropped.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::sessions::window::terminal_text::plain_text;
use crate::shared::formats::schema::js_trim;

/// How far up the pane a command's echo or panel is looked for.
const PANEL_LINES: usize = 200;

/// A line's text without its colours, trimmed.
fn bare(line: &str) -> String {
    js_trim(&plain_text(line)).to_owned()
}

/// RULE: a rule line of the agent's input box.
fn rule(bare: &str) -> bool {
    bare.chars().count() >= 3
        && bare
            .chars()
            .all(|c| matches!(c, '\u{2500}' | '\u{2501}' | '\u{2550}'))
}

/// An input box's prompt mark: Claude Code's, Codex's, or `>`.
fn mark(c: char) -> bool {
    matches!(c, '\u{276f}' | '\u{203a}' | '>')
}

/// CHROME: lines the agents draw around their input box.
fn chrome(line: &str) -> bool {
    let b = bare(line);
    let mut chars = b.chars();
    let one_mark = chars.next().is_some_and(mark) && chars.next().is_none();
    let digits = b.len() - b.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    one_mark
        || rule(&b)
        || b.contains("(shift+tab to cycle)")
        || b.starts_with("\u{23f5}\u{23f5}")
        || b.contains("? for shortcuts")
        || b.starts_with("Image in clipboard")
        || (digits > 0 && b[digits..].starts_with("% context left"))
}

/// `withoutChrome`: each chrome line, and the status line between the box's lower rule and
/// the mode line, dropped.
pub fn without_chrome(lines: &[&str]) -> Vec<String> {
    let status = |at: usize| {
        at > 0 && rule(&bare(lines[at - 1])) && chrome(lines.get(at + 1).copied().unwrap_or(""))
    };
    lines
        .iter()
        .enumerate()
        .filter(|(at, line)| !chrome(line) && !status(*at))
        .map(|(_, line)| (*line).to_owned())
        .collect()
}

/// `panelLines`: the lines that show `command`'s panel, or its output under its echo.
fn panel_lines(screen: &[&str], command: &str) -> Vec<String> {
    let bare: Vec<String> = screen.iter().map(|l| bare(l)).collect();
    let typed = js_trim(command);
    let echo = bare.iter().rposition(|l| {
        let rest = match l.chars().next() {
            Some(c) if mark(c) => {
                l[c.len_utf8()..].trim_start_matches(crate::shared::formats::schema::is_js_space)
            }
            _ => l.as_str(),
        };
        rest == typed
    });
    let top = bare
        .iter()
        .rposition(|l| l.starts_with("\u{2594}\u{2594}\u{2594}"));
    match (top, echo) {
        (None, None) => Vec::new(),
        (Some(top), echo) if echo.is_none_or(|e| top > e) => without_chrome(&screen[top + 1..]),
        (_, Some(echo)) => {
            let end = bare.iter().enumerate().position(|(at, l)| {
                let prompt = l.chars().next().is_some_and(mark)
                    && l.chars()
                        .nth(1)
                        .is_none_or(crate::shared::formats::schema::is_js_space);
                at > echo && (rule(l) || prompt)
            });
            without_chrome(&screen[echo + 1..end.unwrap_or(screen.len())])
        }
        _ => Vec::new(),
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let id = call.arg("session");
    let command = call.arg("command");
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = std::path::Path::new(&dir);
    let Some(r) = crate::sessions::record::store::get(dir, id) else {
        return Some(crate::cli::commands::unreadable(dir, id).answer(call.json));
    };
    let r = Value::Object(r);
    // INFALLIBLE: socket() always names the profile's socket.
    let socket = crate::sessions::window::tmux::socket(call).expect("the profile's tmux socket");
    let Some(pane) = crate::sessions::window::tmux::find_window(call, &r) else {
        // findWindow's listWindows met a tmux that is missing or does not answer.
        return Some(
            match crate::sessions::window::tmux::run(&socket, &["list-sessions"], None) {
                Err(failed) => failed.print(call.json),
                Ok(_) => {
                    crate::cli::output::fail(call.json, "tmux_unavailable", "tmux did not answer")
                }
            },
        );
    };
    if r.get("endedAt").is_some() || pane.is_none_or(|p| p["dead"] == true) {
        return Some(crate::sessions::record::store::session_ended(call.json));
    }
    // A record's window is two strings (RecordSchema).
    let target = (
        r["tmux"]["session"].as_str().unwrap_or_default(),
        r["tmux"]["window"].as_str().unwrap_or_default(),
    );
    let start = format!("-{PANEL_LINES}");
    let out = match crate::sessions::window::tmux::on_window(
        &socket,
        target,
        "capture-pane",
        &["-p", "-e", "-S", &start],
    ) {
        Ok(out) => out,
        Err(failed) => return Some(failed.print(call.json)),
    };
    let out = out.trim_end_matches('\n');
    let all: Vec<&str> = out.split('\n').collect();
    let screen = &all[all.len().saturating_sub(PANEL_LINES)..];
    let lines = panel_lines(screen, command);
    let text: Vec<String> = lines.iter().map(|l| plain_text(l)).collect();
    let data = json!({"session": id, "command": command, "lines": lines});
    Some(say_data(call.json, &data, &text.join("\n")))
}
