//! Rust port of core's `src/lib/format.ts`: counts, durations, money, odds, sizes and first lines
//! as the CLI prints them. tests/cases.rs holds it to the TypeScript's recorded answers.

pub use js_json::bridge as js;
pub mod port;
