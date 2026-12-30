//! API Studio's window in a real WebKit (docs/adr/0065): a page like Mesa's opens it, moves a live part
//! of itself there and back, and can open nothing else.

use mesa_desktop_lib::{main_only, studio_window};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// What the page must say, in its order.
const EXPECTED: [&str; 12] = [
    "web window refused",
    "studio opened",
    "second refused",
    "layout CSS1Compat",
    "page kept",
    "moved edited 1 true true",
    "style rgb(1, 2, 3)",
    "going away stayed",
    "back edited 1 true",
    "again opened",
    "closes with main",
    "end",
];

fn serve(path: &str) -> tauri::http::Response<Vec<u8>> {
    let (mime, body) = match path {
        "/" => ("text/html", include_str!("page.html")),
        "/own.css" => ("text/css", "p { color: rgb(1, 2, 3) }"),
        _ => {
            if let Some(words) = path.strip_prefix("/said/") {
                let words = percent_encoding::percent_decode_str(words).decode_utf8_lossy();
                SAID.lock().unwrap().push(words.into_owned());
            }
            ("text/plain", "")
        }
    };
    tauri::http::Response::builder()
        .header("content-type", mime)
        .body(body.into())
        .unwrap()
}

fn until(what: &str, done: impl Fn() -> bool) -> Result<(), String> {
    let started = Instant::now();
    while !done() {
        if started.elapsed() > Duration::from_secs(60) {
            return Err(format!("{what}: {:#?}", SAID.lock().unwrap()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn check(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    until("the page did not come to its end", || {
        SAID.lock()
            .unwrap()
            .last()
            .is_some_and(|last| last == "end")
    })?;
    let main = app.get_webview_window("main").ok_or("no main window")?;
    main.destroy().map_err(|error| error.to_string())?;
    until("Studio outlived the main window", || {
        app.get_webview_window(studio_window::LABEL).is_none()
    })?;
    let mut said = SAID.lock().unwrap();
    let end = said.len() - 1;
    said.insert(end, "closes with main".into());
    if *said != EXPECTED {
        return Err(format!("the page said {said:#?}"));
    }
    Ok(())
}

fn main() {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    context.config_mut().identifier = "com.example.studio-window".into();
    tauri::Builder::default()
        .register_uri_scheme_protocol("studio-test", |_, request| serve(request.uri().path()))
        .invoke_handler(main_only(tauri::generate_handler![
            studio_window::studio_window_close
        ]))
        .on_window_event(studio_window::watch)
        .setup(|app| {
            app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
            let page = tauri::WebviewUrl::CustomProtocol("studio-test://mesa/".parse()?);
            tauri::WebviewWindowBuilder::new(app, "main", page)
                .visible(false)
                .on_new_window(studio_window::opens(app.handle().clone()))
                .build()?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let failed = check(&handle).err();
                println!("studio window: {}", failed.as_deref().unwrap_or("ok"));
                std::process::exit(failed.is_some().into());
            });
            Ok(())
        })
        .build(context)
        .unwrap()
        // The check ends the process, not the last window.
        .run(|_, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                api.prevent_exit();
            }
        });
}
