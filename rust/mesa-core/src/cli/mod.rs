//! The command line as every command reads and answers it: argv parsed, the command table, refusals, routing and output.

pub mod args;
pub mod ask_secret;
pub mod checks;
pub mod columns;
pub mod commands;
pub mod dispatch;
pub mod help;
pub mod output;
pub mod piped;
pub mod prelude;
pub mod route;
pub mod table;
pub mod unanswered;
