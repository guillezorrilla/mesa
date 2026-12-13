//! The profile's own tmux server as core's backend reads it (sessions/tmux/backend.ts): `tmux -u
//! -L mesa-<profile> -f /dev/null`, five seconds at most. `windows` lists its windows.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let socket = socket(call)?;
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

/// The profile's tmux socket name (`paths.tmuxSocket`).
pub fn socket(call: &Call) -> Option<String> {
    Some(format!("mesa-{}", crate::profile::name(call)?))
}

/// A tmux write that failed, as core's MesaError: its code and message.
#[derive(Debug)]
pub struct Failed {
    pub code: &'static str,
    pub message: String,
}

impl Failed {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// The error as the CLI prints it.
    pub fn print(&self, json: bool) -> ExitCode {
        fail(json, self.code, &self.message)
    }
}

/// backend.ts `tmux`: one call on Mesa's socket; a missing or hung tmux is tmux_unavailable, a
/// failed command is returned.
pub fn run(
    socket: &str,
    args: &[&str],
    input: Option<&[u8]>,
) -> Result<crate::process::Ran, Failed> {
    let mut all = vec!["-u", "-L", socket, "-f", "/dev/null"];
    all.extend_from_slice(args);
    crate::process::run_input("tmux", &all, 5, input).ok_or_else(|| {
        let message = if crate::which::on_path("tmux") {
            "tmux did not answer within 5 s"
        } else {
            "tmux not found on PATH; install with `brew install tmux`"
        };
        Failed::new("tmux_unavailable", message)
    })
}

/// `exact`: a window by exact name.
pub fn exact(project: &str, window: &str) -> String {
    format!("={project}:={window}")
}

/// backend.ts `onWindow`: `command` on one window, its stdout; a failure is not_found.
pub fn on_window(
    socket: &str,
    target: (&str, &str),
    command: &str,
    rest: &[&str],
) -> Result<String, Failed> {
    let exact = exact(target.0, target.1);
    let mut args = vec![command, "-t", exact.as_str()];
    args.extend_from_slice(rest);
    let ran = run(socket, &args, None)?;
    if !ran.ok {
        let message = format!(
            "no window {}:{}: {}",
            target.0,
            target.1,
            ran.detail().unwrap_or_default()
        );
        return Err(Failed::new("not_found", message));
    }
    Ok(ran.stdout)
}

/// format.ts `isShell`: a pane whose current command is a shell, its agent gone.
pub fn is_shell(command: &str) -> bool {
    let name = command.strip_prefix('-').unwrap_or(command);
    ["sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh"].contains(&name)
}

/// backend.ts `sendText`: `text` typed literally (pasted past PASTE_BYTES), then Enter,
/// `delay_ms` later; a pane whose process exited, or one running a shell without `force`, is
/// agent_unavailable.
pub fn send_text(
    socket: &str,
    target: (&str, &str),
    text: &str,
    force: bool,
    delay_ms: u64,
) -> Result<(), Failed> {
    let pane = on_window(
        socket,
        target,
        "display-message",
        &["-p", "#{pane_dead}\t#{pane_current_command}"],
    )?;
    let pane = crate::schema::js_trim(&pane);
    let mut parts = pane.split('\t');
    let dead = parts.next().unwrap_or_default();
    let command = parts.next().unwrap_or_default();
    if dead == "1" || (is_shell(command) && !force) {
        let why = if dead == "1" {
            "its process exited".to_owned()
        } else {
            format!("it runs {command}; force sends anyway")
        };
        let message = format!("no agent in {}:{}: {why}", target.0, target.1);
        return Err(Failed::new("agent_unavailable", message));
    }
    if text.len() > 1024 {
        let buffer = format!("mesa-send-{}", crate::state::uuid().unwrap_or_default());
        let loaded = run(
            socket,
            &["load-buffer", "-b", &buffer, "-"],
            Some(text.as_bytes()),
        )?;
        if !loaded.ok {
            let message = format!(
                "cannot load the text: {}",
                loaded.detail().unwrap_or_default()
            );
            return Err(Failed::new("internal", message));
        }
        let pasted = on_window(socket, target, "paste-buffer", &["-p", "-r", "-b", &buffer]);
        let deleted = run(socket, &["delete-buffer", "-b", &buffer], None);
        // A failed delete-buffer throws from core's finally, over the paste's error.
        deleted?;
        pasted?;
    } else {
        let word = match text.strip_suffix(';') {
            Some(head) => format!("{head}\\;"),
            None => text.to_owned(),
        };
        on_window(socket, target, "send-keys", &["-l", "--", &word])?;
    }
    if delay_ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
    }
    on_window(socket, target, "send-keys", &["Enter"])?;
    Ok(())
}

/// backend.ts `findWindow` of a record's window: `Some(None)` when it has none; `None` when
/// tmux is not there to ask, or does not answer.
pub fn find_window(call: &Call, r: &Value) -> Option<Option<Value>> {
    let session = r["tmux"]["session"].as_str()?;
    match list_windows(&socket(call)?, Some(session))? {
        Listed::Missing => None,
        Listed::Rows(rows) => Some(
            rows.into_iter()
                .find(|w| w["window"] == r["tmux"]["window"]),
        ),
    }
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
