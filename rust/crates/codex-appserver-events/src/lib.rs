//! Rust port of core's `src/agents/codex/appserver/events.ts` (`parseAppServerLine`, `requestKey`):
//! one line of Codex's app-server protocol read as an event. tests/cases.rs holds it to the
//! TypeScript's recorded answers.

pub use js_json::bridge as js;
pub mod port;
