//! A session's start: open, worker, fork, adopt, resume, swap, wake, handoff and the queue.

pub mod additional;
pub mod adopt;
pub mod discover_adopt;
pub mod fork;
pub mod handoff;
pub mod launch;
pub mod open;
pub mod open_command;
pub mod queue;
pub mod receipt;
pub(crate) mod restart;
pub mod resume;
pub mod setup;
pub mod swap;
pub mod switch_view;
pub(crate) mod terminal_model;
