//! What an agent's hooks run (`mesa hook`), the hook files Mesa installs, and the event log they write.

pub mod antigravity;
pub mod ask_guard;
pub mod codex;
pub mod codex_trust;
pub mod command;
pub mod due;
pub mod events;
pub mod file;
pub mod install;
pub(crate) mod person;
pub mod plan;
pub mod pointer;
pub(crate) mod rewake;
pub mod signals;
