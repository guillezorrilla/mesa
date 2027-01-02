//! An advisor (ADR-0039): a bot that other bots and sessions ask and check with, which brings the
//! person only what it cannot settle.

pub mod advises;
pub mod command;
pub mod link;
pub mod log;
pub mod mode;
pub(crate) mod only_reads;
pub mod overdue;
pub mod plan;
pub mod questions;
pub mod reads;
pub mod review;
pub mod store;
