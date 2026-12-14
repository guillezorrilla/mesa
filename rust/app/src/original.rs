//! Where glue once handed a call to the Node CLI: each call is now unanswered (unanswered.rs).

use std::ffi::OsString;
use std::process::ExitCode;

pub fn run(args: &[OsString]) -> ExitCode {
    crate::unanswered::run(args)
}
