//! The hosts the projects of a Linux machine have their code at, and the machine's own sign-in to each
//! (ADR-0057): plain git in every shell there, and the host's own program for pull requests.

mod account;
mod accounts;
mod another;
pub mod bitbucket;
mod choice;
pub mod command;
mod credential;
pub mod hosts;
pub mod identity;
mod notes;
pub mod programs;
mod projects;
pub mod settings;
mod sign_in;
mod state;
pub mod token;
mod tool;
mod tries;
mod waits;
pub mod words;
