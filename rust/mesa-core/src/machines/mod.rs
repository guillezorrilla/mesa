//! Machines (ADR-0048): Mesa on another computer, used from this one over SSH. Only `mesa serve`
//! crosses for commands, each call as JSON on its stdin, and a terminal crosses as `ssh -tt`.
//! A call meant for a machine never runs here: it goes there or fails.

pub mod command;
mod elsewhere;
mod hosts;
mod link;
mod ssh;
mod store;

pub use elsewhere::answer as elsewhere;
pub use store::list;

/// What a company's Mac says of each machine.
pub fn not_applied(name: &str) -> String {
    format!("company rules: not applied on {name}")
}
