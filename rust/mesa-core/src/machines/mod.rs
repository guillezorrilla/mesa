//! Machines (ADR-0048): Mesa on another computer, used from this one over SSH. Only `mesa serve`
//! crosses for commands, each call as JSON on its stdin, a terminal crosses as `ssh -tt`, and the vault
//! as git (ADR-0050).
//! A call meant for a machine never runs here: it goes there or fails.

mod code;
pub mod command;
mod connect;
mod elsewhere;
mod google;
mod hosts;
pub(crate) mod link;
mod own;
mod setup;
mod sign_in;
mod ssh;
pub(crate) mod store;
mod unreached;
pub(crate) mod vault;
mod vault_copy;

pub use elsewhere::answer as elsewhere;
pub use own::askpass::answer as askpass;
pub use store::list;

/// What a company's Mac says of each machine.
pub fn not_applied(name: &str) -> String {
    format!("company rules: not applied on {name}")
}
