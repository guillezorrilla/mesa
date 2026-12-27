//! Rust port of core's `src/git/diff-lines.ts` (`diffLines`, `noteLines`): the rows of `git diff`.
//! tests/cases.rs holds it to the TypeScript's recorded answers.

pub use js_json::bridge as js;
pub mod port;
