//! Rust port of core's `src/sources/html-markdown.ts`: HTML parsed as linkedom does and turned into
//! Markdown by Defuddle 0.19.4's keep-everything conversion, which the 34-line wrapper calls (so the
//! port carries the parser and the conversion, not only the wrapper). tests/cases.rs holds it to the
//! TypeScript's recorded answers.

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
