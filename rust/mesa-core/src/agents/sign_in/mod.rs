//! An agent's sign-in on a machine, made from another computer (ADR-0050): the agent's own sign-in runs
//! there in a terminal nobody sees, the address it prints opens in the person's browser, and the code
//! they paste goes back to it. Nothing of it is kept, and the agent's words are never shown: they can
//! hold the code.

pub mod accounts;
pub mod command;
pub mod default_agent;
pub mod hidden_terminal;
pub mod run;
pub mod talk;
pub mod ways;
