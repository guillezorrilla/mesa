//! Automations: rules, the scheduler under launchd, and each tick's actions.

pub mod action;
pub mod cron;
mod dispatch;
pub mod holder;
pub(crate) mod manual;
pub(crate) mod monitor;
pub mod rules;
pub mod run_event;
pub mod scheduler;
pub mod tick;
pub mod to_bot;
pub mod triggers;
pub(crate) mod words;
