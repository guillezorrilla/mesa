//! A session's start: open, worker, fork, adopt, resume, swap, wake, handoff and the queue.

pub mod additional;
pub mod adopt;
pub mod dependency;
pub mod discover_adopt;
pub mod force_start;
pub mod fork;
pub mod handoff;
pub mod launch;
pub mod open;
pub mod open_command;
pub mod queue_start;
pub mod resume;
pub mod session_resume;
pub mod setup;
pub mod swap;
pub mod switch_view;
pub mod wake;
