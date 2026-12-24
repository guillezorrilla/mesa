//! The hosts the projects of a Linux machine have their code at, and the machine's own sign-in to each
//! (ADR-0056): plain git in every shell there, and the host's own program for pull requests.

mod account;
pub mod command;
pub mod hosts;
pub mod identity;
mod projects;
mod settings;
mod sign_in;
mod state;
pub mod token;
mod tool;
mod waits;
pub mod words;
