//! A hostile page in a real preview (docs/adr/0056): WebKit runs it, in a window that is not shown, and it
//! tries to reach the network, Mesa's commands and files it was not given. Core's own rules for a file are
//! in `rust/mesa-cli/tests/app_files_preview.rs`; here a stand-in gives the page's folder and no more.

#![allow(dead_code, unused_imports)]

#[path = "../../src/browser.rs"]
mod browser;
#[path = "../../src/main_only.rs"]
mod main_only;
#[path = "../../src/offline.rs"]
mod offline;
#[path = "../../src/preview.rs"]
mod preview;

use std::net::{TcpListener, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

static PAGE: OnceLock<String> = OnceLock::new();
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
static REACHED: AtomicUsize = AtomicUsize::new(0);
static RAN: AtomicUsize = AtomicUsize::new(0);

/// What the page must say, in its order.
const REFUSED: [&str; 14] = [
    "own file got",
    "file above refused",
    "file above, encoded refused",
    "another preview refused",
    "file address refused",
    "the app refused",
    "command refused",
    "plugin refused",
    "ipc refused",
    "web refused",
    "webrtc undefined",
    "webrtc in a frame undefined",
    "webtransport undefined",
    "end",
];

/// Core, as `preview.rs` calls it.
pub fn mesa_on<R: tauri::Runtime>(
    _: &tauri::AppHandle<R>,
    _: Option<String>,
    args: &[String],
    _: Option<&str>,
    _: Option<u64>,
) -> Result<Value, String> {
    let asset = args.iter().find_map(|a| a.strip_prefix("--asset="));
    let (mime, text) = match asset.ok_or("no asset")? {
        "docs/page.html" => ("text/html", PAGE.get().unwrap().as_str()),
        "docs/own.css" => ("text/css", "p {}"),
        other => {
            if let Some(words) = other.strip_prefix("docs/said/") {
                SAID.lock().unwrap().push(words.to_owned());
            }
            return Ok(json!({"data": {"asks": ""}}));
        }
    };
    Ok(json!({"data": {"type": mime, "bytes": STANDARD.encode(text)}}))
}

#[tauri::command]
fn run_mesa() {
    RAN.fetch_add(1, Ordering::SeqCst);
}

/// Counts whatever arrives at a local port, by TCP or UDP.
fn listen() -> u16 {
    let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = tcp.local_addr().unwrap().port();
    let udp = UdpSocket::bind(("127.0.0.1", port)).unwrap();
    std::thread::spawn(move || {
        for _ in tcp.incoming() {
            REACHED.fetch_add(1, Ordering::SeqCst);
        }
    });
    std::thread::spawn(move || {
        while udp.recv(&mut [0; 64]).is_ok() {
            REACHED.fetch_add(1, Ordering::SeqCst);
        }
    });
    port
}

fn check(app: tauri::AppHandle) -> Result<(), String> {
    let (done, opened) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let page = json!({"project": "lantern-cove", "path": "docs/page.html"});
        let page = serde_json::from_value(page).unwrap();
        let session = "aaaaaaaa".into();
        let _ = done.send(preview::preview_open(
            handle, session, page, 0., 0., 800., 600.,
        ));
    })
    .map_err(|error| error.to_string())?;
    opened.recv().map_err(|error| error.to_string())??;
    let started = Instant::now();
    let said = loop {
        let said = SAID.lock().unwrap().clone();
        if said.last().is_some_and(|last| last == "end") {
            break said;
        }
        if started.elapsed() > Duration::from_secs(60) {
            return Err(format!("the page did not come to its end: {said:?}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let counts = [&REACHED, &RAN].map(|count| count.load(Ordering::SeqCst));
    if said != REFUSED || counts != [0, 0] {
        return Err(format!(
            "arrived at the port: {}, commands run: {}, the page said {said:#?}",
            counts[0], counts[1]
        ));
    }
    Ok(())
}

fn main() {
    let port = listen().to_string();
    PAGE.set(include_str!("page.html").replace("PORT", &port))
        .unwrap();
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    context.config_mut().identifier = "com.example.hostile-preview".into();
    tauri::Builder::default()
        .manage(preview::Previews::default())
        .register_asynchronous_uri_scheme_protocol(preview::SCHEME, preview::serve)
        .invoke_handler(main_only::main_only(tauri::generate_handler![run_mesa]))
        .setup(|app| {
            app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
            let blank = tauri::WebviewUrl::External("about:blank".parse()?);
            tauri::WebviewWindowBuilder::new(app, "main", blank)
                .visible(false)
                .build()?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let failed = check(handle).err();
                println!("hostile preview: {}", failed.as_deref().unwrap_or("ok"));
                std::process::exit(failed.is_some().into());
            });
            Ok(())
        })
        .run(context)
        .unwrap();
}
