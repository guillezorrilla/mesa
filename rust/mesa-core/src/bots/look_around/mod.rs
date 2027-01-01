//! Look around: a few times a day a bot's agent, with no tools, picks up to five next steps out of what
//! waits for the person. Mesa reads what waits; nothing is changed and nothing starts by itself.

pub(crate) mod command;
pub(crate) mod gather;
pub(crate) mod look;
pub(crate) mod reply;
pub(crate) mod store;
mod view;
