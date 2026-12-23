//! Setting Mesa up for a company (docs/company-setup.md): an admin picks parts, answers a few questions
//! for each, and gets the file their device management takes. A person of that company is told once
//! what it set. The answers are a draft: no rule is ever asked of them, only of the Managed config
//! that device management delivers (ADR-0043).

mod checks;
pub mod command;
mod draft;
mod hand_over;
mod message;
mod parts;
mod products;
mod right;
mod secrets;
mod steps;
mod to_do;
mod told;
mod welcome;

pub(crate) use secrets::{ACCOUNTS, copy, service};
