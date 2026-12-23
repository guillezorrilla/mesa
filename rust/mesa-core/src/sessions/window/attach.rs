//! `mesa attach` (commands/attach.ts over sessions/service/windows.ts `attach` and
//! sessions/window/attach.ts `attachSession`): a session's tmux window here (the attach argv
//! this process becomes), printed for the app's own terminal (--print), or opened in config
//! `terminal.app` through a one-line script (terminal-app.ts `openInApp`).

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

const LAUNCH_SECONDS: u64 = 10;
const WEZTERM_CLI: &str = "/Applications/WezTerm.app/Contents/MacOS/wezterm";

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let given = |flag: &str| call.values.given(flag);
    let (print, app) = (given("print"), given("app"));
    // requireTty: only --app opens a terminal of its own; --print needs none.
    if !print && !app && !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        let message = "not a terminal: run this in one, or use mesa attach --app";
        return Some(usage_error(json, message));
    }
    let id = call.arg("session");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    // ensureBackgroundView, then the config the attach reads, then the record again.
    let unread = || {
        let message = format!("session {id}'s record does not read");
        Some(fail(json, "invalid_config", &message))
    };
    let Some(found) = crate::sessions::record::store::get(Path::new(&dir), id) else {
        return unread();
    };
    if let Err(failure) = crate::agents::claude::background::ensure_view(call, &found) {
        return Some(failure.answer(json));
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let Some(r) = crate::sessions::record::store::get(Path::new(&dir), id) else {
        return unread();
    };
    let (project, window) = (
        r["tmux"]["session"].as_str().unwrap_or_default(),
        r["tmux"]["window"].as_str().unwrap_or_default(),
    );
    let socket = crate::sessions::window::tmux::socket_name(call);
    let exact = crate::sessions::window::tmux::exact(project, window);
    // windowExists: list-panes answers for a live window.
    match crate::sessions::window::tmux::call(
        &socket,
        &["list-panes", "-t", &exact, "-F", "#{pane_id}"],
    ) {
        crate::sessions::window::tmux::Called::Unavailable(message) => {
            return Some(fail(json, "tmux_unavailable", &message));
        }
        crate::sessions::window::tmux::Called::Ran(ran) if !ran.ok => {
            return Some(crate::sessions::record::store::session_ended(json));
        }
        crate::sessions::window::tmux::Called::Ran(_) => {}
    }
    let natural = config["terminal"]["naturalSelection"] == true;
    let Some(view) = crate::sessions::window::tmux::view_id() else {
        return Some(fail(json, "internal", "could not make a view id"));
    };
    let argv =
        crate::sessions::window::tmux::attach_argv(&socket, project, window, &view, natural, print);
    let target = format!("{project}:{window}");
    if print {
        let data = json!({"target": target, "argv": argv});
        return Some(say_data(json, &data, &argv.join(" ")));
    }
    if !app {
        let data = json!({"opened": true, "target": target, "app": null});
        let _ = say_data(json, &data, &format!("attaching to {target} here"));
        return Some(crate::shared::process::become_argv(&argv));
    }
    let terminal = config["terminal"]["app"].as_str().unwrap_or_default();
    let scripts = crate::profile::context::path_of(call, "attachScripts");
    let new_tab = config["terminal"]["wezTermNewTab"] == true;
    if let Err(message) = open_in_app(Path::new(&scripts), terminal, new_tab, id, &argv) {
        return Some(fail(json, "internal", &message));
    }
    let data = json!({"opened": true, "target": target, "app": terminal});
    Some(say_data(
        json,
        &data,
        &format!("attaching to {target} in {terminal}"),
    ))
}

/// terminal-app.ts `openInApp`: `argv` in a one-line script, `<scripts>/<name>.command`, opened
/// with `open -a <app>` (or a WezTerm tab); core's internal failure as `Err`.
pub(crate) fn open_in_app(
    scripts: &Path,
    app: &str,
    wezterm_new_tab: bool,
    name: &str,
    argv: &[String],
) -> Result<(), String> {
    crate::shared::system::needs_mac("opening a terminal app").map_err(|f| f.message)?;
    let path = match std::env::var_os("PATH") {
        None => String::new(),
        Some(p) if p.is_empty() => String::new(),
        Some(p) => format!(
            "export PATH={}\n",
            crate::shared::process::shell_word(&p.to_string_lossy())
        ),
    };
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(scripts)
        .map_err(|e| {
            crate::shared::state::node_error(&e, "mkdir", &scripts.display().to_string())
        })?;
    let file = scripts.join(format!("{name}.command"));
    let words: Vec<String> = argv
        .iter()
        .map(|w| crate::shared::process::shell_word(w))
        .collect();
    let text = format!("#!/bin/sh\n{path}exec {}\n", words.join(" "));
    crate::shared::state::written(&file, text.as_bytes(), 0o700).map_err(|f| f.message)?;
    let file = file.to_string_lossy();
    if app == "WezTerm" && wezterm_new_tab && wezterm_tab(&file)? {
        return Ok(());
    }
    match crate::shared::process::exec("open", &["-a", app, &file], LAUNCH_SECONDS, None) {
        Some(Ok(_)) => Ok(()),
        Some(Err(detail)) => Err(format!("could not open {app}: {detail}")),
        None => Err(format!("could not open {app}: open did not answer")),
    }
}

/// terminal-app.ts `openWezTermTab`: a tab in the active WezTerm window (else its first);
/// `Ok(false)` when WezTerm lists no window, for the normal launch.
fn wezterm_tab(script: &str) -> Result<bool, String> {
    let unread = || Err("could not read WezTerm windows".to_owned());
    let list = ["cli", "list", "--format", "json"];
    let Some(Ok(listed)) = crate::shared::process::exec(WEZTERM_CLI, &list, LAUNCH_SECONDS, None)
    else {
        return Ok(false);
    };
    let Some(Some(Value::Array(panes))) = crate::shared::formats::js_json::parse(&listed) else {
        return unread();
    };
    // Number.isInteger(window_id), on an object.
    let window = |item: &Value| {
        let id = item.as_object()?.get("window_id")?;
        let x = id
            .as_number()
            .map(|_| crate::shared::formats::js_json::number_value(id))?;
        (x.is_finite() && x.fract() == 0.0).then_some(x)
    };
    let active = |item: &&Value| {
        crate::shared::formats::js_json::truthy(item.get("is_active").unwrap_or(&Value::Null))
    };
    let Some((_, x)) = panes
        .iter()
        .filter_map(|item| Some((item, window(item)?)))
        .find(|(item, _)| active(item))
        .or_else(|| panes.iter().find_map(|item| Some((item, window(item)?))))
    else {
        return Ok(false);
    };
    let id = crate::shared::formats::js_json::number_text(x);
    let spawn = ["cli", "spawn", "--window-id", &id, "--", script];
    match crate::shared::process::exec(WEZTERM_CLI, &spawn, LAUNCH_SECONDS, None) {
        Some(Ok(_)) => Ok(true),
        Some(Err(detail)) => Err(format!("could not open WezTerm tab: {detail}")),
        None => Err("could not open WezTerm tab: wezterm did not answer".to_owned()),
    }
}
