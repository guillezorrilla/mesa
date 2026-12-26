//! Rust port of core's `src/agents/claude/stream/events.ts` (`parseStreamLine`): one line of
//! Claude Code's stream-json output read as an event. tests/cases.rs holds it to the TypeScript's
//! recorded answers.

pub use js_json::bridge as js;
pub mod port;
