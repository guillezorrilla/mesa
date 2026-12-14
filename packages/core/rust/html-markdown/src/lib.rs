//! JS bindings for `src/sources/html-markdown.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

mod code;
pub mod convert;
pub mod css;
pub mod dom;
mod entities;
pub mod js;
pub mod math;
pub mod parse;
pub mod port;
pub mod serialize;
pub mod standardize;
mod turndown;
pub mod url;
pub mod utf16;
mod vouch;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `htmlToMarkdown`.
#[napi(js_name = "htmlToMarkdown")]
pub fn html_to_markdown(html: String, url: String) -> napi::Result<String> {
    run(|| port::html_to_markdown(html, url))
}
