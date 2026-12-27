//! Vault capture: a session's decisions and notes saved at a turn's end or by hand.

pub mod by_hand;
pub mod claim;
pub(crate) mod from_slack;
pub mod input;
pub mod items;
pub mod land;
pub(crate) mod source;
pub mod start;
