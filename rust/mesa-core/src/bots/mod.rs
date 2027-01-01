//! Bots (ADR-0039): named agents a person keeps, each a record, a vault note and a Home session.

pub mod advisor;
pub mod apps;
pub mod asks;
pub mod bot_file;
pub(crate) mod checks;
pub mod command;
pub mod cost;
pub mod crew;
pub mod goals;
pub mod home;
pub mod items;
pub mod list;
pub mod look_around;
pub mod memory;
pub mod note;
pub(crate) mod own_run;
pub(crate) mod pins;
pub(crate) mod projects;
pub mod proposals;
pub mod record;
pub mod store;
pub mod suggest;
pub mod templates;
pub mod transfer;
pub mod usage;
pub(crate) mod waits;
