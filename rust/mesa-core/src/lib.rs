//! Mesa's logic, one folder per domain (ADR-0036): every command the `mesa` binary answers, from
//! the argv it was given to the envelope it prints. The `mesa` binary is a thin caller over it.

mod agents;
mod api;
mod audit;
mod automations;
mod bots;
mod cli;
mod code;
mod company;
mod decisions;
mod doctor;
mod files;
mod git;
mod hooks;
mod impact;
mod library;
mod logs;
mod machines;
mod notifications;
mod phone;
mod pr_events;
mod profile;
mod projects;
mod prs;
mod receipts;
mod release;
mod reports;
mod search;
mod serve;
mod sessions;
mod shared;
mod signin;
mod skills;
mod slack;
mod sources;
mod tasks;
mod tickets;
mod usage;
mod vault;
mod worktrees;

pub use cli::route::dispatch;
pub use cli::unanswered;
pub use machines::{askpass, elsewhere};
pub use serve::served;
pub use shared::system::own_programs;
