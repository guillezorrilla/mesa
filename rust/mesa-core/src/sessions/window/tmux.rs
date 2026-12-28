//! The profile's own tmux server as core's backend reads it (sessions/tmux/backend.ts): `tmux -u
//! -L mesa-<profile> -f /dev/null`, five seconds at most. `windows` lists its windows.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::shared::system::{self, System};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let rows = match windows(&socket_name(call), call.one("project")) {
        Ok(rows) => rows,
        Err(failed) => return Some(failed.print(json)),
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
        crate::cli::columns::columns(&rows).join("\n")
    };
    Some(say_data(json, &Value::Array(rows), &text))
}

/// The profile's tmux socket name (`paths.tmuxSocket`).
pub fn socket(call: &Call) -> Option<String> {
    Some(socket_name(call))
}

/// `socket`, which always has a name.
pub fn socket_name(call: &Call) -> String {
    format!("mesa-{}", crate::profile::context::current(call))
}

/// A tmux write that failed, as core's MesaError: its code, message and details.
#[derive(Debug)]
pub struct Failed {
    pub code: &'static str,
    pub message: String,
    pub details: Option<serde_json::Value>,
}

impl Failed {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: None,
        }
    }

    /// The error as the CLI prints it.
    pub fn print(&self, json: bool) -> ExitCode {
        crate::cli::output::fail_with(json, self.code, &self.message, self.details.clone())
    }
}

impl From<Failed> for crate::cli::output::Failure {
    fn from(f: Failed) -> Self {
        Self {
            code: f.code,
            message: f.message,
            details: f.details,
        }
    }
}

impl From<crate::cli::output::Failure> for Failed {
    fn from(f: crate::cli::output::Failure) -> Self {
        Self {
            code: f.code,
            message: f.message,
            details: f.details,
        }
    }
}

/// What each call on the server of `socket` starts with: the one that starts it sets how it is.
fn on(socket: &str) -> [&str; 5] {
    ["-u", "-L", socket, "-f", "/dev/null"]
}

/// backend.ts `tmux`: one call on Mesa's socket; a missing or hung tmux is tmux_unavailable, a
/// failed command is returned.
pub fn run(
    socket: &str,
    args: &[&str],
    input: Option<&[u8]>,
) -> Result<crate::shared::process::Ran, Failed> {
    let mut all = on(socket).to_vec();
    all.extend_from_slice(args);
    crate::shared::process::run_input("tmux", &all, 5, input).ok_or_else(|| {
        let message = if crate::shared::programs::which::on_path("tmux") {
            "tmux did not answer within 5 s".to_owned()
        } else {
            crate::shared::programs::install::no_tmux()
        };
        Failed::new("tmux_unavailable", message)
    })
}

/// `exact`: a window by exact name.
pub fn exact(project: &str, window: &str) -> String {
    format!("={project}:={window}")
}

/// A terminal's fresh view id: `shortId(newId)`, a new ULID's last 8 characters lowercased.
pub fn view_id() -> Option<String> {
    Some(crate::receipts::write::ulid(crate::shared::state::now_ms())?[18..].to_ascii_lowercase())
}

/// backend.ts `attachArgv`: a view session (`_view-<view>`) grouped with the window's tmux session,
/// that window selected, the mouse off under `naturalSelection`, gone once detached. The app's own
/// terminal (`embedded`) gets one line a wheel report, and the links programs print (OSC 8).
pub fn attach_argv(
    socket: &str,
    project: &str,
    window: &str,
    view: &str,
    natural: bool,
    embedded: bool,
) -> Vec<String> {
    let session = format!("_view-{view}");
    let mut argv = vec!["tmux".to_owned()];
    argv.extend(on(socket).map(str::to_owned));
    if embedded {
        argv.extend(["-T", "hyperlinks"].map(str::to_owned));
    }
    argv.extend(["new-session", "-t"].map(str::to_owned));
    argv.extend([format!("={project}"), "-s".into(), session.clone()]);
    argv.extend([
        ";".into(),
        "select-window".into(),
        "-t".into(),
        exact(&session, window),
    ]);
    if natural {
        argv.extend([";", "set-option", "-t"].map(str::to_owned));
        argv.extend([format!("={session}:"), "mouse".into(), "off".into()]);
    }
    if embedded {
        argv.extend([";", "set-option", "-t"].map(str::to_owned));
        argv.extend([
            format!("={session}:"),
            "@mesa-wheel-lines".into(),
            "1".into(),
        ]);
    }
    argv.extend([";", "set-option", "destroy-unattached", "on"].map(str::to_owned));
    argv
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
    type_text(socket, target, text, force)?;
    if delay_ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
    }
    on_window(socket, target, "send-keys", &["Enter"])?;
    Ok(())
}

/// Type without submitting so a dialog can be checked again before Enter.
pub fn type_text(
    socket: &str,
    target: (&str, &str),
    text: &str,
    force: bool,
) -> Result<(), Failed> {
    let pane = on_window(
        socket,
        target,
        "display-message",
        &["-p", "#{pane_dead}\t#{pane_current_command}"],
    )?;
    let pane = crate::shared::formats::schema::js_trim(&pane);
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
        let buffer = format!(
            "mesa-send-{}",
            crate::shared::state::uuid().unwrap_or_default()
        );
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
    Ok(())
}

/// backend.ts `findWindow` of a record's window: `Some(None)` when it has none; `None` when
/// tmux is not there to ask, or does not answer.
pub fn find_window(call: &Call, r: &Value) -> Option<Option<Value>> {
    found_window(call, r).ok()
}

/// `findWindow` with why tmux did not answer: core's tmux_unavailable, or its internal failure.
pub fn found_window(call: &Call, r: &Value) -> Result<Option<Value>, Failed> {
    let session = r["tmux"]["session"].as_str().unwrap_or_default();
    let socket = socket(call).ok_or_else(|| Failed::new("usage", "invalid profile name"))?;
    Ok(windows(&socket, Some(session))?
        .into_iter()
        .find(|w| w["window"] == r["tmux"]["window"]))
}

/// ADR-0001's list format, with the session name first for `-a`.
const FORMAT: &str = "#{session_name}\t#{window_index}\t#{window_name}\t#{pane_pid}\t#{pane_current_command}\t#{pane_current_path}\t#{window_activity}\t#{pane_dead}\t#{pane_dead_status}\t#{pane_dead_signal}\t#{window-size}";

/// What `listWindows` found: tmux missing from PATH (core's tmux_unavailable), or the rows.
pub enum Listed {
    Missing,
    Rows(Vec<Value>),
}

/// `listWindows` on server `socket`: every window, or one project's; none when the server or
/// project is absent. tmux missing is `Missing`; a timeout or any other failure is `None`.
pub fn list_windows(socket: &str, project: Option<&str>) -> Option<Listed> {
    if !crate::shared::programs::which::on_path("tmux") {
        return Some(Listed::Missing);
    }
    windows(socket, project).ok().map(Listed::Rows)
}

/// `listWindows` with core's errors: tmux missing or hung is tmux_unavailable, any other failure
/// `internal`.
pub fn windows(socket: &str, project: Option<&str>) -> Result<Vec<Value>, Failed> {
    let target = project.map(|p| format!("={p}"));
    let mut args = vec!["list-windows"];
    match &target {
        Some(target) => args.extend(["-t", target.as_str()]),
        None => args.push("-a"),
    }
    args.extend(["-F", FORMAT]);
    let ran = match call(socket, &args) {
        Called::Unavailable(message) => return Err(Failed::new("tmux_unavailable", message)),
        Called::Ran(ran) => ran,
    };
    if !ran.ok {
        let detail = ran.detail().unwrap_or_default();
        if nothing_there(detail) {
            return Ok(Vec::new());
        }
        let message = format!("could not list tmux windows: {detail}");
        return Err(Failed::new("internal", message));
    }
    let mut rows = Vec::new();
    for line in ran.stdout.split('\n').filter(|l| !l.is_empty()) {
        let row = parse_window(line)
            .ok_or_else(|| Failed::new("internal", "could not read a tmux window"))?;
        // A terminal's view session repeats its project's windows: they are listed once.
        if !row["project"]
            .as_str()
            .unwrap_or_default()
            .starts_with("_view-")
        {
            rows.push(row);
        }
    }
    Ok(rows)
}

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
        // tmux 3.8 names no pid once the pane's process exited.
        "panePid": if pid.is_empty() { Value::Null } else { json!(number(pid)?) },
        "command": command,
        "path": path,
        "activity": crate::shared::state::iso(seconds * 1000),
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

/// What a tmux call that must answer did: tmux missing or hung is core's tmux_unavailable.
pub enum Called {
    Unavailable(String),
    Ran(crate::shared::process::Ran),
}

/// One call on the profile's server (backend.ts `tmux`): `-u -L <socket> -f /dev/null` first.
pub fn call(socket: &str, args: &[&str]) -> Called {
    if !crate::shared::programs::which::on_path("tmux") {
        return Called::Unavailable(crate::shared::programs::install::no_tmux());
    }
    let mut all = on(socket).to_vec();
    all.extend_from_slice(args);
    match crate::shared::process::run("tmux", &all, 5) {
        Some(ran) => Called::Ran(ran),
        None => Called::Unavailable("tmux did not answer within 5 s".into()),
    }
}

/// A failed call's message, `<what>: <tmux's detail>`, as core's `must` words it.
fn failed(what: &str, ran: &crate::shared::process::Ran) -> String {
    format!("{what}: {}", ran.detail().unwrap_or_default())
}

/// `mesaCommand`: this mesa's words and the profile single-quoted, each argument only when it
/// needs it, `#` doubled for tmux's formats.
pub fn mesa_command(me: &[String], profile: &str, args: &[&str]) -> String {
    let word = |w: &str| {
        if !w.is_empty()
            && w.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            w.to_owned()
        } else {
            crate::shared::process::shell_word(w)
        }
    };
    me.iter()
        .map(|w| crate::shared::process::shell_word(w))
        .chain([
            "--profile".to_owned(),
            crate::shared::process::shell_word(profile),
        ])
        .chain(args.iter().map(|a| word(a)))
        .collect::<Vec<_>>()
        .join(" ")
        .replace('#', "##")
}

/// `paneDiedHook`: the run-shell tmux's pane-died hook runs, for tmux's double quotes.
pub fn pane_died_hook(me: &[String], profile: &str) -> String {
    let mesa = mesa_command(me, profile, &["hook", "tmux", "pane-died", "--"]);
    let command = format!("{mesa} #{{q:session_name}} #{{q:window_name}} >/dev/null 2>&1 || :");
    let mut escaped = String::new();
    for c in command.chars() {
        if matches!(c, '\\' | '"' | '$') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    format!("run-shell -b \"{escaped}\"")
}

/// `SERVER_OPTIONS`, `COPY_BINDINGS` and `WHEEL_BINDINGS` (server-options.ts), each after a `;`.
fn server_options() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |words: &[&str]| {
        out.push(";".into());
        out.extend(words.iter().map(|w| (*w).to_owned()));
    };
    for o in [
        ["-s", "exit-empty", "off"],
        ["-s", "focus-events", "on"],
        ["-g", "remain-on-exit", "on"],
        ["-g", "history-limit", "10000"],
        ["-g", "default-terminal", "tmux-256color"],
        ["-g", "mouse", "on"],
        ["-g", "status", "off"],
        ["-s", "set-clipboard", "external"],
    ] {
        add(&["set-option", o[0], o[1], o[2]]);
    }
    // tmux hands a copy to the terminal too (set-clipboard), which is all a machine with no clipboard has.
    let copy = match system::here() {
        System::Mac => &["copy-pipe-and-cancel", "LC_ALL=en_US.UTF-8 pbcopy"][..],
        System::Linux => &["copy-pipe-and-cancel"],
    };
    for table in ["copy-mode", "copy-mode-vi"] {
        let bind = ["bind-key", "-T", table, "MouseDragEnd1Pane"];
        add(&[&bind[..], &["send-keys", "-X"], copy].concat());
    }
    let lines = "#{?@mesa-wheel-lines,#{@mesa-wheel-lines},5}";
    for table in ["copy-mode", "copy-mode-vi"] {
        for (way, scroll) in [
            ("WheelUpPane", "scroll-up"),
            ("WheelDownPane", "scroll-down"),
        ] {
            add(&[
                "bind-key",
                "-T",
                table,
                way,
                "select-pane",
                "\\;",
                "send-keys",
                "-X",
                "-N",
                lines,
                scroll,
            ]);
        }
    }
    let up = format!("copy-mode -e ; send-keys -X -N '{lines}' scroll-up");
    add(&[
        "bind-key",
        "-T",
        "root",
        "WheelUpPane",
        "if-shell",
        "-F",
        "#{||:#{alternate_on},#{pane_in_mode},#{mouse_any_flag}}",
        "send-keys -M",
        &up,
    ]);
    out
}

/// `nestedAgentVars`: what a Claude Code parent leaves in this process's environment.
pub fn nested_agent_vars() -> Vec<String> {
    std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .filter(|k| k == "CLAUDECODE" || k == "CLAUDE_PID" || k.starts_with("CLAUDE_CODE_"))
        .collect()
}

/// Whether `words` started the server in a unit of its own, where the system has one to give and no
/// server runs: the sessions then outlive the service or the sign-in that opened the first.
fn started_apart(socket: &str, words: &[&str]) -> bool {
    if !crate::shared::system::linux()
        || matches!(call(socket, &["list-sessions"]), Called::Ran(ran) if ran.ok)
    {
        return false;
    }
    let args = [&on(socket)[..], words].concat();
    let apart = crate::shared::launch_agent::run_apart("tmux", &args).is_some();
    if !apart && let Some(why) = crate::shared::launch_agent::unattended() {
        eprintln!("mesa: tmux, with every session in it: {why}");
    }
    apart
}

/// `ensureServer`: starts the profile's server, or updates it, with Mesa's options and hook.
fn ensure_server(socket: &str, me: &[String], profile: &str) -> Result<(), (&'static str, String)> {
    let mut args: Vec<String> = vec!["start-server".into()];
    args.extend(server_options());
    for name in nested_agent_vars() {
        args.extend([";".into(), "set-environment".into(), "-gu".into(), name]);
    }
    args.extend([
        ";".into(),
        "set-hook".into(),
        "-g".into(),
        "pane-died".into(),
        pane_died_hook(me, profile),
    ]);
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if started_apart(socket, &words) {
        return Ok(());
    }
    match call(socket, &words) {
        Called::Unavailable(m) => Err(("tmux_unavailable", m)),
        Called::Ran(ran) if ran.ok => Ok(()),
        Called::Ran(ran) => Err(("internal", failed("could not start tmux", &ran))),
    }
}

/// A window to open (backend.ts `WindowSpec`).
pub struct Spec<'a> {
    pub project: &'a str,
    pub window: &'a str,
    pub cwd: &'a str,
    pub command: &'a str,
    pub env: &'a [(String, String)],
    pub log: Option<&'a str>,
}

/// backend.ts `launch` and `logPipe`: the pane's folder, environment and command, then its output
/// piped to its log with `pipe`'s flags (`-o` keeps a pipe already there).
fn launch_words(spec: &Spec, pipe: &[&str]) -> Vec<String> {
    let mut launch: Vec<String> = vec!["-c".into(), spec.cwd.into()];
    for (k, v) in spec.env {
        launch.extend(["-e".into(), format!("{k}={v}")]);
    }
    launch.extend(["/usr/bin/env".into(), "-C".into(), spec.cwd.into()]);
    if let Some((_, path)) = spec.env.iter().find(|(k, _)| k == "PATH") {
        launch.push(format!("PATH={path}"));
    }
    launch.extend(["/bin/sh".into(), "-c".into(), spec.command.into()]);
    if let Some(log) = spec.log {
        let line = format!("cat >> {}", crate::shared::process::shell_word(log)).replace('#', "##");
        launch.extend([";".into(), "pipe-pane".into()]);
        launch.extend(pipe.iter().map(|f| (*f).to_owned()));
        launch.extend([
            "-t".into(),
            format!("={}:={}", spec.project, spec.window),
            line,
        ]);
    }
    launch
}

/// `respawnWindow`: the window's pane started again in place with `spec`'s command, so every view
/// attached to the window goes on showing it (a view switch); `Err` with core's code and message.
pub fn respawn_window(socket: &str, spec: &Spec) -> Result<(), (&'static str, String)> {
    let launch = launch_words(spec, &[]);
    let mut rest = vec!["-k"];
    rest.extend(launch.iter().map(String::as_str));
    on_window(socket, (spec.project, spec.window), "respawn-pane", &rest)
        .map(|_| ())
        .map_err(|failed| (failed.code, failed.message))
}

/// `endPane`: what runs in the window's pane ended, the window kept with its pane dead.
pub fn end_pane(socket: &str, target: (&str, &str)) -> Result<(), Failed> {
    on_window(socket, target, "respawn-pane", &["-k", "/usr/bin/true"]).map(|_| ())
}

/// `openWindow`: the window in the project's tmux session, made with it when missing, its output
/// piped to `log`; `Err` with core's code and message.
pub fn open_window(
    socket: &str,
    me: &[String],
    profile: &str,
    spec: &Spec,
) -> Result<(), (&'static str, String)> {
    ensure_server(socket, me, profile)?;
    let session = format!("={}", spec.project);
    let in_session_target = format!("={}:", spec.project);
    let launch = launch_words(spec, &["-o"]);
    let open = |in_session: bool| {
        let mut args: Vec<String> = if in_session {
            vec![
                "new-window".into(),
                "-d".into(),
                "-t".into(),
                in_session_target.clone(),
            ]
        } else {
            vec![
                "new-session".into(),
                "-d".into(),
                "-s".into(),
                spec.project.into(),
            ]
        };
        args.extend(["-n".into(), spec.window.into()]);
        args.extend(launch.iter().cloned());
        if !in_session {
            for (k, _) in spec.env {
                args.extend([
                    ";".into(),
                    "set-environment".into(),
                    "-t".into(),
                    session.clone(),
                    "-u".into(),
                    k.clone(),
                ]);
            }
        }
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        call(socket, &words)
    };
    let has = match call(socket, &["has-session", "-t", &session]) {
        Called::Unavailable(m) => return Err(("tmux_unavailable", m)),
        Called::Ran(ran) => ran.ok,
    };
    let mut opened = open(has);
    // Another mesa made the project's session since has-session asked: open in it instead.
    if let Called::Ran(ran) = &opened
        && !ran.ok
        && !has
        && ran
            .detail()
            .unwrap_or_default()
            .contains("duplicate session")
    {
        opened = open(true);
    }
    match opened {
        Called::Unavailable(m) => Err(("tmux_unavailable", m)),
        Called::Ran(ran) if ran.ok => Ok(()),
        Called::Ran(ran) => Err((
            "internal",
            failed(
                &format!("could not open {}:{}", spec.project, spec.window),
                &ran,
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::attach_argv;

    #[test]
    fn only_the_apps_own_terminal_asks_tmux_for_links() {
        let asks = |embedded| {
            attach_argv("s", "p", "w", "v", false, embedded)
                .windows(2)
                .any(|w| w == ["-T", "hyperlinks"])
        };
        assert!(asks(true));
        assert!(!asks(false));
    }
}
