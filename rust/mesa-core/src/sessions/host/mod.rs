//! A Structured session's host (ADR-0029): its process, socket, chat and controls.

pub mod chat_follow;
pub mod chat_merge;
pub mod client;
mod codex_modes;
pub mod controls;
pub mod live_chat;
pub(crate) mod mode_kept;
pub mod session;
pub mod structured;
mod unhooked;
