//! Sign-off (ADR-0039): a lead, a bot whose verdict the pull requests of other bots wait for before
//! they reach the person.

pub mod command;
pub mod forced;
pub mod hold;
pub mod lead;
pub mod notice;
pub mod pull;
pub mod store;
