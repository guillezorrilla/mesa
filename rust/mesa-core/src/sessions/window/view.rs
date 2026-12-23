//! `mesa view` (sessions/window/view.ts `viewProject`, the tmux backend's `openView` and
//! `viewAttachArgv`): a project's sessions side by side, each of its windows linked into a pane
//! of one view window laid out by its mesa.yaml `tmux.layout`, attached here (this process
//! becomes the attach) or opened in config `terminal.app` (sessions/window/attach.rs `open_in_app`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

/// The layout of a view whose project's mesa.yaml names none: tmux's own even split.
const DEFAULT_LAYOUT: &str = "tiled";

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let app = call.values.given("app");
    // requireTty, before the command looks at anything.
    if !app && !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        let message = "not a terminal: run this in one, or use mesa view --app";
        return Some(usage_error(json, message));
    }
    let project = call.one("project")?;
    let config = match crate::profile::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let registry_file = crate::profile::context::path(call, "registry")?;
    let registry = match crate::projects::registry::registry_read(Path::new(&registry_file)) {
        Ok(registry) => registry,
        Err(failure) => return Some(failure.answer(json)),
    };
    let Some(entry) = registry.iter().find(|e| e["name"] == project) else {
        let message = format!("no project named {project}; see mesa projects");
        return Some(fail(json, "not_found", &message));
    };
    let layout = match crate::projects::registry::project_full(entry["path"].as_str()?) {
        Ok(file) => file["tmux"]["layout"]
            .as_str()
            .unwrap_or(DEFAULT_LAYOUT)
            .to_owned(),
        Err(failure) => return Some(failure.answer(json)),
    };
    let socket = crate::sessions::window::tmux::socket(call)?;
    let windows = match crate::sessions::window::tmux::windows(&socket, Some(project)) {
        Ok(windows) => windows,
        Err(failed) => return Some(failed.print(json)),
    };
    let open: Vec<&str> = windows
        .iter()
        .filter_map(|w| w["window"].as_str())
        .collect();
    let sessions = crate::profile::context::path(call, "sessions")?;
    let records = match crate::sessions::record::store::listed(Path::new(&sessions)) {
        Ok(records) => records,
        Err(failure) => return Some(failure.answer(json)),
    };
    let shown: Vec<Value> = records
        .into_iter()
        .map(Value::Object)
        .filter(|r| {
            r["project"] == project && !crate::shared::formats::js_json::truthy(&r["endedAt"])
        })
        .filter(|r| {
            r["tmux"]["window"]
                .as_str()
                .is_some_and(|w| open.contains(&w))
        })
        .collect();
    if shown.is_empty() {
        let message = format!("no session of {project} has a window to view; mesa open {project}");
        return Some(fail(json, "not_found", &message));
    }
    let server = ["tmux", "-u", "-L", &socket, "-f", "/dev/null"].map(str::to_owned);
    // openView: each pane a session holding only its linked window, so killing it exits the pane.
    let view = format!("_view-{}", crate::sessions::window::tmux::view_id()?);
    let view_target = crate::sessions::window::tmux::exact(&view, project);
    let mut panes = Vec::new();
    for r in &shown {
        let pane_view = format!("_view-{}", crate::sessions::window::tmux::view_id()?);
        let target = crate::sessions::window::tmux::exact(
            r["tmux"]["session"].as_str()?,
            r["tmux"]["window"].as_str()?,
        );
        let mut argv = server.to_vec();
        argv.extend(
            [
                "new-session",
                "-s",
                &pane_view,
                "/usr/bin/true",
                ";",
                "set-option",
                "destroy-unattached",
                "on",
                ";",
                "set-option",
                "-w",
                "remain-on-exit",
                "off",
                ";",
                "link-window",
                "-k",
                "-s",
                &target,
                "-t",
                &format!("={pane_view}:0"),
            ]
            .map(str::to_owned),
        );
        let words: Vec<String> = argv
            .iter()
            .map(|w| crate::shared::process::shell_word(w))
            .collect();
        panes.push([
            "/bin/sh".to_owned(),
            "-c".to_owned(),
            format!("unset TMUX; exec {}", words.join(" ")),
        ]);
    }
    let mut args: Vec<String> = ["new-session", "-d", "-s", &view, "-n", project]
        .map(str::to_owned)
        .to_vec();
    args.extend(panes[0].iter().cloned());
    for pane in &panes[1..] {
        args.extend([";", "split-window", "-t", &view_target].map(str::to_owned));
        args.extend(pane.iter().cloned());
        args.extend([";", "select-layout", "-t", &view_target, "tiled"].map(str::to_owned));
    }
    let close = || {
        crate::sessions::window::tmux::run(
            &socket,
            &["kill-session", "-t", &format!("={view}")],
            None,
        )
    };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match crate::sessions::window::tmux::run(&socket, &words, None) {
        Err(failed) => return Some(failed.print(json)),
        Ok(ran) if !ran.ok => {
            let message = format!(
                "could not open the view: {}",
                ran.detail().unwrap_or_default()
            );
            return Some(fail(json, "internal", &message));
        }
        Ok(_) => {}
    }
    match crate::sessions::window::tmux::run(
        &socket,
        &["select-layout", "-t", &view_target, &layout],
        None,
    ) {
        Err(failed) => return Some(failed.print(json)),
        Ok(ran) if !ran.ok => {
            let _ = close();
            let detail = ran.detail().unwrap_or_default().to_owned();
            let message = format!("tmux cannot lay out a view as {layout}: {detail}");
            return Some(usage_error(json, &message));
        }
        Ok(_) => {}
    }
    // viewAttachArgv: tmux removes the view, and its panes' terminals, once it is detached.
    let mut argv = server.to_vec();
    argv.extend(
        [
            "attach-session",
            "-t",
            &format!("={view}"),
            ";",
            "set-option",
            "destroy-unattached",
            "on",
        ]
        .map(str::to_owned),
    );
    let ids: Vec<&Value> = shown.iter().map(|r| &r["id"]).collect();
    let count = if ids.len() == 1 {
        "1 session".to_owned()
    } else {
        format!("{} sessions", ids.len())
    };
    let terminal = config["terminal"]["app"].as_str().filter(|_| app);
    let data = json!({"opened": true, "project": project, "sessions": ids, "layout": layout, "app": terminal});
    let Some(terminal) = terminal else {
        let _ = say_data(
            json,
            &data,
            &format!("viewing {count} of {project}, {layout}, here"),
        );
        return Some(crate::shared::process::become_argv(&argv));
    };
    let scripts = crate::profile::context::path(call, "attachScripts")?;
    let new_tab = config["terminal"]["wezTermNewTab"] == true;
    let name = format!("view-{project}");
    match crate::sessions::window::attach::open_in_app(
        Path::new(&scripts),
        terminal,
        new_tab,
        &name,
        &argv,
    ) {
        Ok(()) => {}
        failed => {
            // No terminal will ever attach it, so nothing would remove it.
            let _ = close();
            let message = match failed {
                Err(message) => message,
                _ => format!("could not open {terminal}"),
            };
            return Some(fail(json, "internal", &message));
        }
    }
    Some(say_data(
        json,
        &data,
        &format!("viewing {count} of {project}, {layout}, in {terminal}"),
    ))
}
