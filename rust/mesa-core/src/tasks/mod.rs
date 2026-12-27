//! Task graphs and decision gates in `tasks.json`.

pub mod activity;
pub mod commands;
pub mod create;
pub(crate) mod criteria;
pub mod file;
pub mod follow;
pub mod gate_advice;
pub(crate) mod pins;
pub mod ready;
pub mod reuse;
pub mod spec_file;
pub mod start;
mod verification;
