//! `mesa machines move`: what is on this Mac copied to one of its machines (ADR-0051), with the engine of
//! `mesa profile move`: the same units, steps and journal, and a target that is reached over SSH. The Mac
//! plans and keeps the journal; the machine (line/arrive.rs) reads, writes and removes what it is told to.

mod again;
mod chats;
pub mod command;
mod copy;
mod earlier;
mod ends;
mod gather;
mod line;
mod paths;
mod plan;
mod progress;
mod projects;
mod sending;
mod settings;
mod skills;
mod start;
mod vault;
mod words;

use line::{arrive, there, wire};
use projects::{folder, in_git, keys, taken};
