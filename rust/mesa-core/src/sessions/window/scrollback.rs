//! `mesa scrollback`: what a session's terminal has shown, its history and its screen, which tmux keeps
//! and no terminal attached to it holds.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::sessions::window::live::LiveWindow;
use crate::sessions::window::terminal_text::plain_text;

pub fn answer(call: &Call) -> ExitCode {
    read(call).unwrap_or_else(|failure| failure.answer(call.json))
}

fn read(call: &Call) -> Result<ExitCode, Failure> {
    let last = match call.values.value("lines").map(str::parse::<usize>) {
        None => usize::MAX,
        Some(Ok(lines)) if lines > 0 => lines,
        Some(_) => return Ok(usage_error(call.json, "--lines must be a positive integer")),
    };
    let id = call.arg("session");
    let window = LiveWindow::of(call, id)?;
    let asked = "#{pane_width} #{mouse_any_flag}";
    let said = window.run("display-message", &["-p", asked])?;
    let (columns, mouse) = said.trim().split_once(' ').unwrap_or_default();
    // Joined, a line the terminal wrapped is one again.
    let shown = window.run("capture-pane", &["-p", "-e", "-J", "-S", "-"])?;
    let shown = match call.values.given("plain") {
        true => plain_text(&shown),
        false => shown,
    };
    let mut lines: Vec<&str> = shown
        .split('\n')
        .map(|line| line.trim_end_matches(' '))
        .collect();
    while lines
        .last()
        .is_some_and(|line| plain_text(line).trim().is_empty())
    {
        lines.pop();
    }
    let text = lines[lines.len().saturating_sub(last)..].join("\n");
    let data = json!({
        "session": id,
        "text": text,
        "columns": columns.parse::<u32>().unwrap_or(80),
        // A program that takes the mouse has the terminal to itself: its own find is the one to use.
        "mouse": mouse == "1",
    });
    Ok(say_data(call.json, &data, &plain_text(&text)))
}
