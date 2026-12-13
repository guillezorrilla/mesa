//! The Rust port of `src/sources/html-markdown.ts`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

/// Port of `htmlToMarkdown` (`src/sources/html-markdown.ts:44`).
/// `Err` names HTML this port does not vouch for, which the original converts.
/// Synchronous: the original's await holds no I/O, and a sync binding keeps tokio out.
pub fn html_to_markdown(html: String, url: String) -> Result<String, String> {
    crate::convert::html_to_markdown(&html, &url).map_err(str::to_owned)
}
