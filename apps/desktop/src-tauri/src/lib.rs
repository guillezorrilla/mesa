mod awake;
mod bridge;
mod browser;
mod downloads;
mod events;
mod follow;
mod gate;
mod install_location;
mod listen;
mod machines;
mod main_only;
pub use main_only::main_only;
mod menu;
mod notifications;
mod offline;
pub mod preview;
mod profile;
mod quit;
mod server;
mod shell_path;
pub mod studio_window;
mod terminal;
mod updater;

use serde_json::Value;
use tauri::Manager;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_window_state::StateFlags;

/// Runs `mesa <args>` with the current environment (MESA_PROFILE included, profile.rs), `stdin` on its stdin
/// when given (a secret, never argv), and returns its envelope: through the Command server
/// (server.rs, ADR-0030), else spawned. With a `machine`, there and nowhere else (machines/).
#[tauri::command]
async fn run_mesa(
    app: tauri::AppHandle,
    args: Vec<String>,
    stdin: Option<String>,
    machine: Option<String>,
    limit_ms: Option<u64>,
) -> Result<Value, String> {
    // Off the main thread so a slow command never freezes the window.
    tauri::async_runtime::spawn_blocking(move || {
        mesa_on(&app, machine, &args, stdin.as_deref(), limit_ms)
    })
    .await
    .map_err(|e| format!("run_mesa task failed: {e}"))?
}

/// `mesa <args>` on `machine` when one is given, else here.
fn mesa_on<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    machine: Option<String>,
    args: &[String],
    stdin: Option<&str>,
    limit_ms: Option<u64>,
) -> Result<Value, String> {
    match machine {
        Some(machine) => app
            .state::<machines::Machines>()
            .run(&machine, args, stdin, limit_ms),
        None => server::run(args, stdin, limit_ms),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Some(result) = notifications::background(&std::env::args().skip(1).collect::<Vec<_>>()) {
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    shell_path::fix();
    let launch_profile = profile::resolve();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // The window reopens where it was, at its size, after a quit, an update, or a profile switch:
        // the plugin saves on RunEvent::Exit, which `exit` and an async command's `restart` both fire.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    StateFlags::SIZE
                        | StateFlags::POSITION
                        | StateFlags::MAXIMIZED
                        | StateFlags::FULLSCREEN,
                )
                .build(),
        )
        .manage(awake::Awake::default())
        .manage(terminal::Terms::default())
        .manage(follow::Follows::default())
        .manage(events::FileWatches::default())
        .manage(machines::Machines::default())
        .manage(updater::Updates::default())
        .manage(preview::Previews::default())
        .manage(quit::Closing::default())
        .on_window_event(|window, event| {
            quit::watch(window, event);
            studio_window::watch(window, event);
        })
        .register_asynchronous_uri_scheme_protocol(
            preview::SCHEME,
            |context, request, responder| {
                preview::serve(context, request, responder, |app, machine, args| {
                    mesa_on(app, machine, args, None, None)
                })
            },
        )
        .setup(move |app| {
            // Built here, not by Tauri, as only a builder can say which windows its page may open.
            let main = &app.config().app.windows[0];
            tauri::WebviewWindowBuilder::from_config(app.handle(), main)?
                .on_new_window(studio_window::opens(app.handle().clone()))
                .build()?;
            menu::install(app)?;
            install_location::warn(app.handle());
            updater::start(app.handle());
            listen::watch_lock(app.handle());
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                if updater::asks_to_install(&event.urls()) {
                    tauri::async_runtime::spawn(updater::check(
                        handle.clone(),
                        updater::Trigger::Link,
                    ));
                }
            });
            // Started by the link (`mesa update install` with the app closed): macOS may deliver
            // it before the listener above exists, and the plugin then only keeps it as current.
            let current = app.deep_link().get_current().ok().flatten();
            if current.is_some_and(|urls| updater::asks_to_install(&urls)) {
                tauri::async_runtime::spawn(updater::check(
                    app.handle().clone(),
                    updater::Trigger::Link,
                ));
            }
            events::start(app.handle(), &launch_profile);
            if let Err(error) = tauri::async_runtime::block_on(notifications::install(
                app.handle().clone(),
                launch_profile,
                std::env::var("MESA_OPEN_NOTIFICATION").ok(),
            )) {
                eprintln!("native notifications unavailable: {error}");
            }
            if let Err(error) = browser::serve_selection(app.handle()) {
                eprintln!("native browser selection unavailable: {error}");
            }
            Ok(())
        })
        .invoke_handler(main_only(tauri::generate_handler![
            run_mesa,
            menu::show_about,
            machines::machine_show,
            machines::machine_connect,
            awake::awake_hold,
            awake::awake_release,
            listen::listen_start,
            listen::listen_stop,
            profile::profile_switch,
            terminal::term_open,
            terminal::install_open,
            terminal::welcome_open,
            terminal::term_write,
            terminal::term_resize,
            terminal::term_ready,
            terminal::term_close,
            terminal::clipboard_write,
            downloads::download_save,
            follow::follow_open,
            follow::api_follow_open,
            follow::sign_in_open,
            follow::code_sign_in_open,
            follow::follow_ready,
            follow::follow_write,
            follow::follow_close,
            events::files_watch,
            events::files_unwatch,
            notifications::notification_status,
            notifications::notification_request_permission,
            notifications::notification_send,
            notifications::notification_take_opened,
            browser::browser_open,
            browser::browser_navigate,
            browser::browser_bounds,
            browser::browser_hide,
            browser::browser_show,
            browser::browser_close,
            browser::browser_probe,
            browser::browser_back,
            browser::browser_forward,
            browser::browser_reload,
            browser::browser_pick_start,
            browser::browser_pick_result,
            browser::browser_owner,
            updater::update_status,
            updater::update_check,
            updater::update_later,
            updater::update_install,
            updater::update_open_page,
            updater::update_quit,
            preview::preview_open,
            preview::preview_allow,
            preview::preview_state,
            quit::close_heard,
            studio_window::studio_window_close,
            studio_window::studio_window_focus
        ]))
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // A quit ends every chat's follow with it (follow.rs), and a machine's connection.
            if let tauri::RunEvent::Exit = event {
                app.state::<follow::Follows>().close_all();
                app.state::<machines::Machines>().close();
            }
        });
}

#[cfg(test)]
mod tests {
    /// WebKit suspends a hidden page after about 4 minutes unless the window asks for less: the
    /// page then answers nothing until it is shown (ADR-0048, "The hidden page").
    #[test]
    fn a_hidden_window_is_slowed_and_never_suspended() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        for window in config["app"]["windows"].as_array().unwrap() {
            assert_eq!(window["backgroundThrottling"], "throttle");
        }
    }
}
