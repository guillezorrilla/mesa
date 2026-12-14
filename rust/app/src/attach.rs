//! `mesa attach` (commands/attach.ts over sessions/service/windows.ts `attach` and
//! sessions/window/attach.ts `attachSession`): a session's tmux window here (the attach argv
//! this process becomes), printed for the app's own terminal (--print), or opened in config
//! `terminal.app` through a one-line script (terminal-app.ts `openInApp`).

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};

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
    let id = call.one("session")?;
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::path(call, "sessions")?;
    // ensureBackgroundView, then the config the attach reads, then the record again.
    let found = crate::records::get(Path::new(&dir), id)?;
    if let Err(failure) = crate::claude_background::ensure_view(call, &found)? {
        return Some(failure.answer(json));
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let r = crate::records::get(Path::new(&dir), id)?;
    let (project, window) = (
        r["tmux"]["session"].as_str()?,
        r["tmux"]["window"].as_str()?,
    );
    let socket = crate::tmux::socket(call)?;
    let exact = crate::tmux::exact(project, window);
    // windowExists: list-panes answers for a live window.
    match crate::tmux::call(&socket, &["list-panes", "-t", &exact, "-F", "#{pane_id}"]) {
        crate::tmux::Called::Unavailable(message) => {
            return Some(fail(json, "tmux_unavailable", message));
        }
        crate::tmux::Called::Ran(ran) if !ran.ok => {
            return Some(crate::records::session_ended(json));
        }
        crate::tmux::Called::Ran(_) => {}
    }
    let natural = config["terminal"]["naturalSelection"] == true;
    let argv = crate::tmux::attach_argv(
        &socket,
        project,
        window,
        &crate::tmux::view_id()?,
        natural,
        print,
    );
    let target = format!("{project}:{window}");
    if print {
        let data = json!({"target": target, "argv": argv});
        return Some(say_data(json, &data, &argv.join(" ")));
    }
    if !app {
        let data = json!({"opened": true, "target": target, "app": null});
        let _ = say_data(json, &data, &format!("attaching to {target} here"));
        return Some(crate::process::become_argv(&argv));
    }
    let terminal = config["terminal"]["app"].as_str()?;
    let scripts = crate::profile::path(call, "attachScripts")?;
    let new_tab = config["terminal"]["wezTermNewTab"] == true;
    if let Err(message) = open_in_app(Path::new(&scripts), terminal, new_tab, id, &argv)? {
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
) -> Option<Result<(), String>> {
    let path = match std::env::var_os("PATH") {
        None => String::new(),
        Some(p) if p.is_empty() => String::new(),
        Some(p) => format!(
            "export PATH={}\n",
            crate::process::shell_word(&p.into_string().ok()?)
        ),
    };
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(scripts)
        .ok()?;
    let file = scripts.join(format!("{name}.command"));
    let words: Vec<String> = argv.iter().map(|w| crate::process::shell_word(w)).collect();
    let text = format!("#!/bin/sh\n{path}exec {}\n", words.join(" "));
    crate::state::write_atomic(&file, text.as_bytes(), 0o700)?;
    let file = file.to_str()?;
    if app == "WezTerm" && wezterm_new_tab {
        match wezterm_tab(file)? {
            Ok(true) => return Some(Ok(())),
            Ok(false) => {}
            Err(message) => return Some(Err(message)),
        }
    }
    Some(
        match crate::process::exec("open", &["-a", app, file], LAUNCH_SECONDS, None)? {
            Ok(_) => Ok(()),
            Err(detail) => Err(format!("could not open {app}: {detail}")),
        },
    )
}

/// terminal-app.ts `openWezTermTab`: a tab in the active WezTerm window (else its first);
/// `Ok(false)` when WezTerm lists no window, for the normal launch.
fn wezterm_tab(script: &str) -> Option<Result<bool, String>> {
    let unread = || Err("could not read WezTerm windows".to_owned());
    let list = ["cli", "list", "--format", "json"];
    let Ok(listed) = crate::process::exec(WEZTERM_CLI, &list, LAUNCH_SECONDS, None)? else {
        return Some(Ok(false));
    };
    let Some(panes) = crate::js_json::parse(&listed)? else {
        return Some(unread());
    };
    let Value::Array(panes) = panes else {
        return Some(unread());
    };
    // Number.isInteger(window_id), on an object.
    let window = |item: &Value| {
        let id = item.as_object()?.get("window_id")?;
        let x = id.as_number().map(|_| crate::js_json::number_value(id))?;
        (x.is_finite() && x.fract() == 0.0).then_some(x)
    };
    let active =
        |item: &&Value| crate::js_json::truthy(item.get("is_active").unwrap_or(&Value::Null));
    let pane = panes
        .iter()
        .filter(|item| window(item).is_some())
        .find(active)
        .or_else(|| panes.iter().find(|item| window(item).is_some()));
    let Some(pane) = pane else {
        return Some(Ok(false));
    };
    let id = crate::js_json::number_text(window(pane)?);
    let spawn = ["cli", "spawn", "--window-id", &id, "--", script];
    Some(
        match crate::process::exec(WEZTERM_CLI, &spawn, LAUNCH_SECONDS, None)? {
            Ok(_) => Ok(true),
            Err(detail) => Err(format!("could not open WezTerm tab: {detail}")),
        },
    )
}
