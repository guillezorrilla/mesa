//! The hosts the projects of a Linux machine have their code at, and the machine's own sign-in to each
//! (ADR-0057): plain git in every shell there, and the host's own program for pull requests.

mod account;
pub mod bitbucket;
pub mod command;
mod credential;
pub(crate) mod github;
pub mod hosts;
pub mod identity;
mod notes;
pub mod programs;
mod projects;
pub(crate) use projects::tags;
pub mod settings;
mod sign_in;
mod state;
mod tool;
mod waits;
pub mod words;
