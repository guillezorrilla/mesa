//! What keeps a preview's view off the network where its page's content policy does not reach
//! (docs/adr/0056).

use std::ffi::{c_char, c_void, CStr};
use std::sync::mpsc::channel;
use std::time::Duration;

use objc2::runtime::AnyObject;
use objc2::{msg_send, rc::Retained, sel};
use objc2_foundation::{NSArray, NSString};
use tauri::{Runtime, Webview};

/// What reaches out past a content policy and has a switch: WebRTC, connecting ahead for a
/// `<link rel=preconnect>`, and WebTransport.
const WAYS: [&str; 3] = [
    "PeerConnectionEnabled",
    "LinkPreconnect",
    "WebTransportEnabled",
];

extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}
/// macOS's handle for every library the app has loaded.
const LOADED: *mut c_void = -2isize as *mut c_void;

type Endpoint = extern "C" fn(*const c_char, *const c_char) -> *mut AnyObject;
type Proxy = extern "C" fn(*const AnyObject, *const c_void) -> *mut AnyObject;

/// Keeps `view` off the network; an error when this macOS cannot, for the view to be closed. Called in the
/// same turn of the main thread as the view is made, so before its page can run.
pub fn keep<R: Runtime>(view: &Webview<R>) -> Result<(), String> {
    let (done, kept) = channel();
    view.with_webview(move |platform| {
        // Safety: a live WKWebView, handed over on the main thread.
        let _ = done.send(unsafe { cut_off(platform.inner().cast()) });
    })
    .map_err(|error| error.to_string())?;
    match kept.recv_timeout(Duration::from_secs(1)) {
        Ok(Some(())) => Ok(()),
        _ => Err("Mesa cannot keep a page off the network on this macOS, so it does not show it. It needs macOS 14 or later.".into()),
    }
}

/// None when a part of it is not there.
unsafe fn cut_off(view: *mut AnyObject) -> Option<()> {
    let configuration: Retained<AnyObject> = msg_send![view, configuration];

    let preferences: Retained<AnyObject> = msg_send![&configuration, preferences];
    turn_off(&preferences)?;

    // A `<link>` that looks a name up has no switch, but WebKit leaves it out in a view with a proxy. This
    // one is not there, so what else would go by it goes nowhere.
    let store: Retained<AnyObject> = msg_send![&configuration, websiteDataStore];
    let takes: bool = msg_send![&store, respondsToSelector: sel!(setProxyConfigurations:)];
    if !takes {
        return None;
    }
    let endpoint: Endpoint = std::mem::transmute(found(c"nw_endpoint_create_host")?);
    let proxy: Proxy = std::mem::transmute(found(c"nw_proxy_config_create_http_connect")?);
    let nowhere = Retained::from_raw(endpoint(c"127.0.0.1".as_ptr(), c"1".as_ptr()))?;
    let proxy = Retained::from_raw(proxy(&*nowhere, std::ptr::null()))?;
    let proxies = NSArray::from_retained_slice(&[proxy]);
    let _: () = msg_send![&store, setProxyConfigurations: &*proxies];
    Some(())
}

/// Turns `WAYS` off by the switches WebKit has for them, which are not in its public headers.
unsafe fn turn_off(preferences: &AnyObject) -> Option<()> {
    let class = preferences.class();
    let lists: bool = msg_send![class, respondsToSelector: sel!(_features)];
    let sets: bool = msg_send![preferences, respondsToSelector: sel!(_setEnabled:forFeature:)];
    if !lists || !sets {
        return None;
    }
    let features: Retained<NSArray<AnyObject>> = msg_send![class, _features];
    let mut left = WAYS.to_vec();
    for feature in features.iter() {
        let key: Retained<NSString> = msg_send![&feature, key];
        let key = key.to_string();
        if left.contains(&key.as_str()) {
            let _: () = msg_send![preferences, _setEnabled: false, forFeature: &*feature];
            left.retain(|way| *way != key);
        }
    }
    left.is_empty().then_some(())
}

/// A function macOS has from version 14: looked up, as the app would not start on an older one if linked.
fn found(name: &CStr) -> Option<*mut c_void> {
    // Safety: only looks the name up.
    let at = unsafe { dlsym(LOADED, name.as_ptr()) };
    (!at.is_null()).then_some(at)
}
