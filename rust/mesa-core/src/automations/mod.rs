//! Automations: rules, the scheduler under launchd, and each tick's actions.

pub mod action;
pub mod cron;
pub mod holder;
pub(crate) mod manual;
pub mod rules;
pub mod run_event;
pub mod scheduler;
pub mod tick;
pub mod to_bot;
pub mod triggers;
