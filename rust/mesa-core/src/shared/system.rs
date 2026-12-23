//! Which system Mesa runs on, for the modules that do one thing in two ways (ADR-0049). Their callers do
//! not ask.

use crate::cli::output::Failure;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum System {
    Mac,
    Linux,
}

/// This system; a debug build given `MESA_TEST_SYSTEM` acts as that one, so either's cases run on both.
pub fn here() -> System {
    #[cfg(debug_assertions)]
    match std::env::var("MESA_TEST_SYSTEM").as_deref() {
        Ok("linux") => return System::Linux,
        Ok("macos") => return System::Mac,
        _ => {}
    }
    match cfg!(target_os = "linux") {
        true => System::Linux,
        false => System::Mac,
    }
}

pub fn linux() -> bool {
    here() == System::Linux
}

/// Refuses `what`, which only a Mac can do, on Linux.
pub fn needs_mac(what: &str) -> Result<(), Failure> {
    match here() {
        System::Mac => Ok(()),
        System::Linux => Err(Failure::new(
            "needs_mac",
            format!("{what} needs the Mac: this is a Linux machine"),
        )),
    }
}
