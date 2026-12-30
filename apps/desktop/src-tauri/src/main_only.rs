//! Mesa's commands are for Mesa's own page. Tauri takes a page of a scheme the app registers for one of
//! the app's own, so an HTML preview would reach them all: every other webview is refused here
//! (docs/adr/0056).

use tauri::{ipc::Invoke, Runtime};

pub(crate) const MAIN: &str = "main";

/// `commands` for the main webview alone.
pub fn main_only<R: Runtime>(
    commands: impl Fn(Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        if invoke.message.webview_ref().label() == MAIN {
            return commands(invoke);
        }
        invoke.resolver.reject("only Mesa's own page may do this");
        true
    }
}

#[cfg(test)]
mod tests {
    use super::main_only;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
    use tauri::webview::InvokeRequest;

    #[tauri::command]
    fn run_mesa() -> &'static str {
        "ran"
    }

    fn asks(label: &str, url: &str, cmd: &str) -> Result<String, String> {
        let app = mock_builder()
            .register_uri_scheme_protocol(crate::preview::SCHEME, |_, _| {
                tauri::http::Response::new(Vec::new())
            })
            .invoke_handler(main_only(tauri::generate_handler![run_mesa]))
            .build(mock_context(noop_assets()))
            .unwrap();
        let view = tauri::WebviewWindowBuilder::new(&app, label, Default::default())
            .build()
            .unwrap();
        let request = InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::default(),
            headers: Default::default(),
            // The worst case: the page has the key Tauri puts in every webview.
            invoke_key: INVOKE_KEY.to_string(),
        };
        get_ipc_response(&view, request)
            .map(|body| body.deserialize::<String>().unwrap())
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_preview_and_a_web_page_reach_no_command_and_mesas_page_does() {
        assert_eq!(
            asks("main", "tauri://localhost/", "run_mesa").unwrap(),
            "ran"
        );
        // API Studio's own window has no commands either: the main page makes its calls.
        for label in ["browser-aaaaaaaa", crate::studio_window::LABEL] {
            for url in [
                "mesa-preview://aaaaaaaa/report.html",
                "tauri://localhost/",
                "https://tide.test/",
            ] {
                assert!(asks(label, url, "run_mesa").is_err(), "{label} {url}");
                // One of Tauri's own, which its capability keeps to the main webview.
                assert!(
                    asks(label, url, "plugin:event|listen").is_err(),
                    "{label} {url}"
                );
            }
        }
    }
}
