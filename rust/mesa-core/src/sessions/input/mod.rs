//! What a person sends a session: prompts, reviews, browser picks, images and terminal input.

pub mod browser;
pub mod browser_open;
pub mod change_review;
pub mod chat;
pub mod continue_limited;
pub(crate) mod handoff;
pub mod idle_delivery;
pub mod image;
pub mod queue;
pub mod review_notes;
pub mod review_send;
pub mod send;
pub mod terminal_input;
