//! Ctrl-C heard as a word to end, by a command that has something to put away first.

use std::sync::atomic::{AtomicBool, Ordering};

const SIGINT: i32 = 2;
/// SIG_DFL.
const DEFAULT: usize = 0;

static PRESSED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
}

extern "C" fn pressed_now(_: i32) {
    PRESSED.store(true, Ordering::Relaxed);
    // SAFETY: signal is async-signal-safe. A second Ctrl-C ends the process at once.
    unsafe { signal(SIGINT, DEFAULT) };
}

/// The next Ctrl-C only sets `pressed`.
pub(crate) fn watch() {
    let handler = pressed_now as extern "C" fn(i32);
    // SAFETY: the handler does only what is async-signal-safe.
    unsafe { signal(SIGINT, handler as usize) };
}

pub(crate) fn pressed() -> bool {
    PRESSED.load(Ordering::Relaxed)
}
