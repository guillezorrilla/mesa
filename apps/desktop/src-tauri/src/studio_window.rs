//! API Studio's own window (docs/adr/0065). The main page opens it with `window.open` and draws in it
//! itself, so it has no page of its own: it is one blank page that goes nowhere, and the main page
//! alone calls Mesa's commands.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::{main_only::MAIN, quit::to_front};
use objc2::MainThreadMarker;
use objc2_web_kit::WKUserContentController;
use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::{
    AppHandle, Emitter, Manager, Runtime, Url, WebviewUrl, WebviewWindowBuilder, Window,
    WindowEvent,
};

pub const LABEL: &str = "api-studio";
const BLANK: &str = "about:blank";
/// How long the main page has to take Studio back before its window closes anyway.
const TAKES_BACK_WITHIN: Duration = Duration::from_secs(3);
/// Which window is open, so a close that waited never ends the next one.
static OPENED: AtomicU64 = AtomicU64::new(0);

/// Answers the main page's `window.open`: one blank window for Studio, and nothing else.
pub fn opens<R: Runtime>(
    app: AppHandle<R>,
) -> impl Fn(Url, NewWindowFeatures) -> NewWindowResponse<R> + Send + 'static {
    move |url, features| {
        if url.as_str() != BLANK || app.get_webview_window(LABEL).is_some() {
            return NewWindowResponse::Deny;
        }
        // Of its own: wry takes Mesa's message channel off a shared one when this window ends.
        if let Some(main_thread) = MainThreadMarker::new() {
            let own = unsafe { WKUserContentController::new(main_thread) };
            let page = &features.opener().target_configuration;
            unsafe { page.setUserContentController(&own) };
        }
        let built = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::External(url))
            .window_features(features)
            .title("API Studio")
            .inner_size(1200., 800.)
            .min_inner_size(560., 420.)
            .on_navigation(|url| url.as_str() == BLANK)
            .build();
        match built {
            Ok(window) => {
                OPENED.fetch_add(1, Ordering::SeqCst);
                NewWindowResponse::Create { window }
            }
            Err(error) => {
                eprintln!("API Studio window: {error}");
                NewWindowResponse::Deny
            }
        }
    }
}

/// Its close button asks the main page to take Studio back first; the main window's end is its end.
pub fn watch<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let app = window.app_handle();
    match (window.label(), event) {
        (LABEL, WindowEvent::CloseRequested { api, .. }) => {
            api.prevent_close();
            let _ = app.emit_to(MAIN, "studio://closing", ());
            let (app, asked) = (app.clone(), OPENED.load(Ordering::SeqCst));
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(TAKES_BACK_WITHIN).await;
                if OPENED.load(Ordering::SeqCst) == asked {
                    end(&app);
                }
            });
        }
        (LABEL, WindowEvent::Destroyed) => {
            let _ = app.emit_to(MAIN, "studio://closing", ());
        }
        (MAIN, WindowEvent::Destroyed) => end(app),
        _ => {}
    }
}

fn end<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.destroy();
    }
}

/// Closes it, once the main page has taken Studio back; done when another may open.
#[tauri::command]
pub async fn studio_window_close<R: Runtime>(app: AppHandle<R>) {
    end(&app);
    while app.get_webview_window(LABEL).is_some() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Puts Studio's window, or with `main` Mesa's, in front.
#[tauri::command]
pub fn studio_window_focus<R: Runtime>(app: AppHandle<R>, main: bool) -> Result<(), String> {
    let window = app
        .get_window(if main { MAIN } else { LABEL })
        .ok_or("the window is closed")?;
    to_front(&window).map_err(|error| error.to_string())
}
