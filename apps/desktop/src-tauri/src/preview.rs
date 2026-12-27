//! An HTML file of a checkout in a session's browser view, sandboxed (docs/adr/0056). The page is served
//! under a scheme of its own, and only to the view it was opened in; which files it is given is core's to
//! say (`mesa files preview`). It has no network, no downloads and no windows, keeps nothing, and a link
//! out of it only tells the app, which asks the person.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use base64::{engine::general_purpose::STANDARD, Engine};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::http::{header, Response, StatusCode, Uri};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{
    AppHandle, Emitter, Manager, Runtime, UriSchemeContext, Url, WebviewBuilder, WebviewUrl,
};

use crate::browser::{bounds, label};
use crate::offline;

pub const SCHEME: &str = "mesa-preview";

/// What a page may load and reach: its own scheme, what it makes itself, and no address on the network.
const POLICY: &str = "default-src mesa-preview: data: blob: 'unsafe-inline' 'unsafe-eval'; \
    connect-src mesa-preview: data: blob:; frame-src mesa-preview:; object-src 'none'; \
    form-action 'none'; base-uri mesa-preview:";

/// The page to show, on `machine` when its project is there.
#[derive(Clone, Deserialize)]
pub struct Page {
    machine: Option<String>,
    project: String,
    checkout: Option<String>,
    path: String,
}

struct Preview {
    page: Page,
    /// The page it is on now: a link may have led on to another.
    at: String,
    /// The folders outside the page's own that the person allowed, and those they were asked about.
    allowed: Vec<String>,
    asked: HashSet<String>,
}

/// The previews shown, each by the label of its view.
#[derive(Default)]
pub struct Previews(Mutex<HashMap<String, Preview>>);

impl Previews {
    /// Lets go of the preview in the view `label`; whether there was one.
    pub fn end(&self, label: &str) -> bool {
        self.0.lock().unwrap().remove(label).is_some()
    }

    pub fn has(&self, label: &str) -> bool {
        self.0.lock().unwrap().contains_key(label)
    }

    /// The machine to ask and the command that gives `asset` to the page in the view `label`.
    fn command(&self, label: &str, asset: &str) -> Option<(Option<String>, Vec<String>)> {
        let previews = self.0.lock().unwrap();
        let Preview { page, allowed, .. } = previews.get(label)?;
        // Each value with its flag: a file's name may start with a dash.
        let mut args: Vec<String> = ["--json", "files", "preview"].map(String::from).into();
        args.push(format!("--asset={asset}"));
        args.extend(page.checkout.iter().map(|c| format!("--checkout={c}")));
        args.extend(allowed.iter().map(|folder| format!("--allow={folder}")));
        args.extend(["--".into(), page.project.clone(), page.path.clone()]);
        Some((page.machine.clone(), args))
    }

    /// The preview in the view `label` is on the page at `path` now.
    fn moved(&self, label: &str, path: &str) {
        if let Some(preview) = self.0.lock().unwrap().get_mut(label) {
            preview.at = path.to_owned();
        }
    }

    fn state(&self, label: &str) -> Option<State> {
        let previews = self.0.lock().unwrap();
        let preview = previews.get(label)?;
        let allowed = |folder: &&String| !preview.allowed.contains(folder);
        Some(State {
            path: preview.at.clone(),
            asked: preview.asked.iter().filter(allowed).cloned().collect(),
        })
    }

    /// Whether the person still has to be asked about `folder`: once in a preview's life.
    fn asks(&self, label: &str, folder: &str) -> bool {
        let mut previews = self.0.lock().unwrap();
        previews
            .get_mut(label)
            .is_some_and(|preview| preview.asked.insert(folder.to_owned()))
    }
}

/// What the app may have missed of a preview while its panel was hidden.
#[derive(Serialize)]
pub struct State {
    path: String,
    /// The folders asked for that are not allowed.
    asked: Vec<String>,
}

/// Something the page in a session's preview wants, for the person to decide.
#[derive(Clone, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind", content = "value")]
enum Wants {
    Folder(String),
    Link(String),
}
#[derive(Clone, Serialize)]
struct Moved {
    session: String,
    path: String,
}
#[derive(Clone, Serialize)]
struct Asked {
    session: String,
    wants: Wants,
}

fn ask<R: Runtime>(app: &AppHandle<R>, session: &str, wants: Wants) {
    let session = session.to_owned();
    let _ = app.emit_to("main", "preview://asks", Asked { session, wants });
}

/// The file of the checkout `uri` names, when it is an address of `label`'s own preview.
fn asset_of(label: &str, uri: &Uri) -> Option<String> {
    let session = label.strip_prefix("browser-")?;
    let path = uri.path().strip_prefix('/')?;
    let own = uri.scheme_str() == Some(SCHEME) && uri.host() == Some(session);
    let path = percent_decode_str(path).decode_utf8().ok()?;
    own.then(|| path.into_owned())
}

/// The answer to a page: the file core gave, else a refusal that does not say why.
fn answer(given: Option<&Value>) -> Response<Vec<u8>> {
    let file = given.and_then(|data| {
        let bytes = STANDARD.decode(data["bytes"].as_str()?).ok()?;
        Some((data["type"].as_str()?, bytes))
    });
    let (status, mime, bytes) = match file {
        Some((mime, bytes)) => (StatusCode::OK, mime, bytes),
        None => (StatusCode::NOT_FOUND, "text/plain", Vec::new()),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_SECURITY_POLICY, POLICY)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::REFERRER_POLICY, "no-referrer")
        .header(header::X_DNS_PREFETCH_CONTROL, "off")
        .body(bytes)
        .unwrap_or_default()
}

/// Serves the page in the view that asks; no other view is given anything.
pub fn serve<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
    read: impl FnOnce(&AppHandle<R>, Option<String>, &[String]) -> Result<Value, String>
        + Send
        + 'static,
) {
    let app = context.app_handle().clone();
    let label = context.webview_label().to_owned();
    // Off the main thread, which the window draws on.
    tauri::async_runtime::spawn_blocking(move || {
        let previews = app.state::<Previews>();
        let given = asset_of(&label, request.uri())
            .and_then(|asset| previews.command(&label, &asset))
            .and_then(|(machine, args)| read(&app, machine, &args).ok())
            .map(|envelope| envelope["data"].clone());
        if let Some(folder) = given.as_ref().and_then(|data| data["asks"].as_str()) {
            if previews.asks(&label, folder) {
                let session = label.trim_start_matches("browser-");
                ask(&app, session, Wants::Folder(folder.to_owned()));
            }
        }
        responder.respond(answer(given.as_ref()));
    });
}

/// Whether the view may go to `url` by itself: only on to another page of the same preview.
fn stays(session: &str, url: &Url) -> bool {
    url.scheme() == "about" || (url.scheme() == SCHEME && url.host_str() == Some(session))
}

fn address(session: &str, path: &str) -> Result<Url, String> {
    let mut url = Url::parse(&format!("{SCHEME}://{session}/")).map_err(|e| e.to_string())?;
    url.path_segments_mut()
        .map_err(|()| "the preview has no address")?
        .pop_if_empty()
        .extend(path.split('/'));
    Ok(url)
}

/// Shows `page` in the session's view, in place of what was there.
#[tauri::command]
pub fn preview_open(
    app: AppHandle,
    session: String,
    page: Page,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let label = label(&session)?;
    let rect = bounds(x, y, width, height)?;
    let url = address(&session, &page.path)?;
    let window = app.get_window("main").ok_or("main window is unavailable")?;
    if let Some(view) = app.get_webview(&label) {
        view.close().map_err(|error| error.to_string())?;
    }
    let preview = Preview {
        at: page.path.clone(),
        page,
        allowed: Vec::new(),
        asked: HashSet::new(),
    };
    let previews = app.state::<Previews>();
    previews.0.lock().unwrap().insert(label.clone(), preview);
    // Where the page tries to go besides its own files: a web address is the person's to open.
    let leaves = {
        let (app, session) = (app.clone(), session.clone());
        move |url: &Url| {
            if matches!(url.scheme(), "http" | "https") {
                ask(&app, &session, Wants::Link(url.to_string()));
            }
        }
    };
    let opens = leaves.clone();
    let shown_in = (app.clone(), label.clone(), session.clone());
    let builder = WebviewBuilder::new(&label, WebviewUrl::CustomProtocol(url))
        // Its own cookies and storage, gone with it.
        .incognito(true)
        .on_download(|_, _| false)
        .on_new_window(move |url, _| {
            opens(&url);
            NewWindowResponse::Deny
        })
        .on_page_load(move |_, load| {
            let (app, label, session) = &shown_in;
            let uri = load.url().as_str().parse().ok();
            let path = uri.and_then(|uri| asset_of(label, &uri));
            if let (PageLoadEvent::Finished, Some(path)) = (load.event(), path) {
                app.state::<Previews>().moved(label, &path);
                let session = session.clone();
                let _ = app.emit_to("main", "preview://page", Moved { session, path });
            }
        })
        .on_navigation(move |url| {
            let stays = stays(&session, url);
            if !stays {
                leaves(url);
            }
            stays
        });
    let shown = window
        .add_child(builder, rect.position, rect.size)
        .map_err(|error| error.to_string())
        .and_then(|view| {
            offline::keep(&view).inspect_err(|_| {
                let _ = view.close();
            })
        });
    if shown.is_err() {
        previews.end(&label);
    }
    shown
}

/// Lets the session's preview load the files right in `folder`, one it was asked about, and loads it again.
#[tauri::command]
pub fn preview_allow(app: AppHandle, session: String, folder: String) -> Result<(), String> {
    let label = label(&session)?;
    let view = app.get_webview(&label).ok_or("the preview is closed")?;
    {
        let previews = app.state::<Previews>();
        let mut previews = previews.0.lock().unwrap();
        let preview = previews.get_mut(&label).ok_or("the preview is closed")?;
        if !preview.asked.contains(&folder) {
            return Err("the page did not ask for this folder".into());
        }
        preview.allowed.push(folder);
    }
    view.eval("location.reload()")
        .map_err(|error| error.to_string())
}

/// The page the session's preview is on, and the folders it still waits for.
#[tauri::command]
pub fn preview_state(app: AppHandle, session: String) -> Result<State, String> {
    let state = app.state::<Previews>().state(&label(&session)?);
    state.ok_or("the preview is closed".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const VIEW: &str = "browser-aaaaaaaa";

    fn shown() -> Previews {
        let page = Page {
            machine: None,
            project: "lantern-cove".into(),
            checkout: Some("/src/lantern-cove".into()),
            path: "docs/report.html".into(),
        };
        let previews = Previews::default();
        let preview = Preview {
            at: page.path.clone(),
            page,
            allowed: vec!["shared".into()],
            asked: HashSet::new(),
        };
        previews.0.lock().unwrap().insert(VIEW.into(), preview);
        previews
    }

    fn asset(label: &str, uri: &str) -> Option<String> {
        asset_of(label, &uri.parse().unwrap())
    }

    #[test]
    fn a_page_is_given_files_only_in_its_own_view_and_by_core() {
        let own = "mesa-preview://aaaaaaaa/docs/a%20b.css?v=1";
        assert_eq!(asset(VIEW, own).as_deref(), Some("docs/a b.css"));
        // The window's own page, another session's view, and a page that names another session.
        assert_eq!(asset("main", own), None);
        assert_eq!(asset("browser-bbbbbbbb", own), None);
        assert_eq!(asset(VIEW, "mesa-preview://bbbbbbbb/docs/a.css"), None);

        let previews = shown();
        assert!(previews.command("browser-bbbbbbbb", "docs/a.css").is_none());
        let (_, args) = previews.command(VIEW, "--allow=.").unwrap();
        assert_eq!(
            args.join(" "),
            "--json files preview --asset=--allow=. --checkout=/src/lantern-cove --allow=shared -- lantern-cove docs/report.html"
        );
        assert!(previews.end(VIEW) && !previews.has(VIEW));
        assert!(previews.command(VIEW, "docs/a.css").is_none());
    }

    #[test]
    fn a_folder_is_asked_about_once() {
        let previews = shown();
        assert!(previews.asks(VIEW, "docs"));
        assert!(!previews.asks(VIEW, "docs"));
        assert!(previews.asks(VIEW, ""));
        assert!(!previews.asks("browser-bbbbbbbb", "docs"));
        // A panel that was hidden is told what is still open: not a folder that was allowed.
        previews.asks(VIEW, "shared");
        previews.moved(VIEW, "docs/more.html");
        let mut state = previews.state(VIEW).unwrap();
        state.asked.sort();
        assert_eq!(state.path, "docs/more.html");
        assert_eq!(state.asked, ["", "docs"]);
    }

    #[test]
    fn every_answer_keeps_the_page_off_the_network() {
        let given = json!({"type": "text/css", "bytes": "Ym9keXt9"});
        let refused = json!({"asks": "shared"});
        for (data, status, body) in [
            (Some(&given), 200, "body{}"),
            (Some(&refused), 404, ""),
            (None, 404, ""),
        ] {
            let answer = answer(data);
            assert_eq!(answer.status(), status);
            assert_eq!(answer.body(), body.as_bytes());
            let policy = answer.headers()["content-security-policy"]
                .to_str()
                .unwrap();
            assert!(!policy.contains("http") && !policy.contains('*') && !policy.contains("ipc"));
            assert!(policy.contains("connect-src mesa-preview: data: blob:;"));
        }
    }

    #[test]
    fn it_goes_nowhere_but_on_in_its_own_preview() {
        let url = address("aaaaaaaa", "docs/a b?.html").unwrap();
        assert_eq!(url.as_str(), "mesa-preview://aaaaaaaa/docs/a%20b%3F.html");
        assert!(stays("aaaaaaaa", &url));
        for away in [
            "mesa-preview://bbbbbbbb/docs/report.html",
            "https://tide.test/",
            "file:///etc/hosts",
            "tauri://localhost/",
            "mesa://file/lantern-cove/README.md",
            "data:text/html,hello",
        ] {
            assert!(!stays("aaaaaaaa", &away.parse().unwrap()), "{away}");
        }
    }
}
