//! `mesa serve`, the Command server the app reaches the CLI through (ADR-0030, ADR-0032).

pub mod call;
pub mod changes;
pub mod lines;
pub mod open;
pub mod request;
pub mod served;
pub mod server;
pub mod socket;
mod upkeep;
