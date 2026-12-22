//! The Audit log (CONTEXT.md, ADR-0044, docs/audit-log.md): one JSON object a line for each kept Receipt,
//! session start and end, usage reading and event, chained by number and hash, written to a folder
//! by hand or sent to the company's sink by the scheduler. No line holds a prompt, a reply, a
//! file's content, a key or a share link: `records` names what goes in, `line` cleans it again.

mod chain;
pub mod command;
mod deliver;
pub mod event;
mod export;
mod line;
mod records;
mod reduce;
pub mod sink;
pub mod status;
pub mod who;
