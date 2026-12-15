//! Defuddle 0.19.4 as `src/sources/web.ts` runs it (`Defuddle(parseHTML(html).document, url, {
//! useAsync: false })`), then its content through the html-markdown unit. Modules follow Defuddle's
//! own: `defuddle.rs` (the Defuddle class), `metadata.rs`, `constants.rs`, `removals/`, and the
//! rest. Every step either runs as Defuddle runs it or names, as `Err`, the input it does not
//! vouch for; the caller then runs the original.

#![forbid(unsafe_code)]

mod callouts;
mod comments;
mod constants;
mod content_boundary;
pub mod defuddle;
mod extractor_output;
mod extractor_registry;
mod footnotes;
mod github;
mod image_rules;
mod images;
pub mod metadata;
pub mod removals;
pub mod schema;
pub mod standardize;
mod url;
mod utils;
pub mod web;
