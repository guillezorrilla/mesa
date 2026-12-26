//! A session's end: stop, remove, a pane that died, its descendants and its start's receipt.

pub mod descendants;
pub mod pane_died;
pub mod receipt;
pub mod remove;
pub mod stop;
pub mod worker_sleep;
