//! Asking a bot where the work is (ADR-0039): the label `bot:<name>` on a ticket, or a comment that
//! starts with `@mesa <name>` on a ticket or a pull request, becomes a prompt in the bot's Home. The
//! scheduler's tick finds them as it finds what starts an automation (automations/tick.rs).

pub mod ask;
pub mod brake;
pub mod look;
pub mod mark;
pub mod notice;
pub mod prompt;
pub mod seen;
pub mod settings;
pub mod show;
pub mod trigger;
