//! Git as core runs it on a project's checkout: status, diffs, writes, stashes, sync and text.

pub mod branch_diff;
pub mod command;
pub mod commands;
pub mod diff;
pub mod discard;
pub mod exclude;
pub mod history;
pub mod hook_fix;
pub mod insight;
pub mod patch_files;
pub mod pull_requests;
pub mod recipes;
pub mod remote;
pub mod resolve;
pub mod stash;
pub mod sync;
pub(crate) mod test_file;
pub mod text;
pub mod write;
