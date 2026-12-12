//! The profile's own tmux server as core's backend reads it (sessions/tmux/backend.ts): `tmux -u
//! -L mesa-<profile> -f /dev/null`, five seconds at most. `windows` lists its windows.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let socket = format!("mesa-{}", crate::profile::name(call)?);
    let rows = match list_windows(&socket, call.one("project"))? {
        Listed::Rows(rows) => rows,
        Listed::Missing => {
            let message = "tmux not found on PATH; install with `brew install tmux`";
            return Some(fail(json, "tmux_unavailable", message));
        }
    };
    let text = if rows.is_empty() {
        "no Mesa tmux windows".to_string()
    } else {
        let cells: Vec<[String; 3]> = rows
            .iter()
            .map(|w| {
                let text = |k: &str| w[k].as_str().unwrap_or_default().to_string();
                let shown = if w["dead"] == true {
                    "(exited)".to_string()
                } else {
                    text("command")
                };
                [
                    format!("{}:{}", text("project"), text("window")),
                    shown,
                    text("path"),
                ]
            })
            .collect();
        let rows: Vec<Vec<&str>> = cells
            .iter()
            .map(|c| c.iter().map(String::as_str).collect())
            .collect();
        crate::columns::columns(&rows).join("\n")
    };
    Some(say_data(json, &Value::Array(rows), &text))
}

/// ADR-0001's list format, with the session name first for `-a`.
const FORMAT: &str = "#{session_name}\t#{window_index}\t#{window_name}\t#{pane_pid}\t#{pane_current_command}\t#{pane_current_path}\t#{window_activity}\t#{pane_dead}\t#{pane_dead_status}\t#{pane_dead_signal}\t#{window-size}";

/// What `listWindows` found: tmux missing from PATH (core's tmux_unavailable), or the rows.
pub enum Listed {
    Missing,
    Rows(Vec<Value>),
}

/// `listWindows` on server `socket`: every window, or one project's; none when the server or
/// project is absent. A timeout or any other failure is `None`, for the original.
pub fn list_windows(socket: &str, project: Option<&str>) -> Option<Listed> {
    if !crate::which::on_path("tmux") {
        return Some(Listed::Missing);
    }
    let target = project.map(|p| format!("={p}"));
    let mut args = vec!["-u", "-L", socket, "-f", "/dev/null", "list-windows"];
    match &target {
        Some(target) => args.extend(["-t", target.as_str()]),
        None => args.push("-a"),
    }
    args.extend(["-F", FORMAT]);
    let ran = crate::process::run("tmux", &args, 5)?;
    if !ran.ok {
        return nothing_there(ran.detail()?).then_some(Listed::Rows(Vec::new()));
    }
    let mut rows = Vec::new();
    for line in ran.stdout.split('\n').filter(|l| !l.is_empty()) {
        let row = parse_window(line)?;
        // A terminal's view session repeats its project's windows: they are listed once.
        if !row["project"].as_str()?.starts_with("_view-") {
            rows.push(row);
        }
    }
    Some(Listed::Rows(rows))
}

/// NOTHING_THERE: tmux's answers when there is nothing to list.
pub fn nothing_there(detail: &str) -> bool {
    let connecting = detail
        .find("error connecting to ")
        .is_some_and(|at| detail[at..].contains("(No such file or directory)"));
    detail.contains("no server running")
        || connecting
        || detail.contains("can't find session")
        || detail.contains("no current target")
}

/// `parseWindow`; `None` for a number JavaScript would read differently from Rust.
fn parse_window(line: &str) -> Option<Value> {
    let mut parts = line.split('\t');
    let mut next = || parts.next().unwrap_or_default();
    let (project, index, window, pid, command, path) =
        (next(), next(), next(), next(), next(), next());
    let (activity, dead, status, signal, size) = (next(), next(), next(), next(), next());
    let number = |s: &str| {
        s.parse::<u32>()
            .ok()
            .filter(|_| s.bytes().all(|b| b.is_ascii_digit()))
    };
    let seconds: i64 = activity
        .parse()
        .ok()
        .filter(|_| activity.bytes().all(|b| b.is_ascii_digit()))?;
    let mut row = json!({
        "project": project,
        "window": window,
        "index": number(index)?,
        "panePid": number(pid)?,
        "command": command,
        "path": path,
        "activity": crate::state::iso(seconds * 1000),
        "dead": dead == "1",
        "held": size == "manual",
    });
    if !status.is_empty() && status.bytes().all(|b| b.is_ascii_digit()) {
        row["deadStatus"] = json!(number(status)?);
    }
    if !signal.is_empty() {
        row["deadSignal"] = json!(signal);
    }
    Some(row)
}
