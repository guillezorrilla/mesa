//! Where glue once handed a call to the Node CLI: each call is now unanswered (unanswered.rs).
//! rust/final-sweep answers these cases in Rust and removes this file.

use std::ffi::OsString;
use std::process::ExitCode;

pub fn run(args: &[OsString]) -> ExitCode {
    crate::unanswered::run(args)
}

pub fn run_with_stdin(args: &[OsString], _input: &[u8]) -> ExitCode {
    crate::unanswered::run(args)
}

/// Says the call is unanswered and gives no output to use.
pub fn capture_with_stdin(args: &[OsString], _input: &[u8]) -> Option<(u8, Vec<u8>)> {
    let _ = crate::unanswered::run(args);
    None
}
