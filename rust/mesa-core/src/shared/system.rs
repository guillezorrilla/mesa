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

/// The person's own programs, as an agent's installer puts them in ~/.local/bin, on PATH on Linux: a
/// command SSH runs starts no login shell, which is what adds the folder. main's own step, before any
/// thread starts.
pub fn own_programs() {
    let Some(home) = std::env::var("HOME")
        .ok()
        .filter(|h| linux() && !h.is_empty())
    else {
        return;
    };
    let own = format!("{home}/.local/bin");
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin".into());
    if !path.split(':').any(|folder| folder == own) {
        // SAFETY: main calls this first, while this process has one thread.
        unsafe { std::env::set_var("PATH", format!("{own}:{path}")) };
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
