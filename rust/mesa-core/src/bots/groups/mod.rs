//! Groups: a few bots and the person in one chat (ADR-0068). A group is a record (store.rs) and what
//! was said in it with whose turn it is (log.rs, round.rs); each member answers in a separate chat of
//! its own (turns.rs).

pub(crate) mod command;
pub(crate) mod log;
pub(crate) mod prompt;
pub(crate) mod round;
pub(crate) mod store;
pub(crate) mod turns;
