//! packages/cli/src/ask-secret.ts `terminalSecret`: a secret typed at the terminal without echo.
//! The question goes to stderr, then the characters up to Enter, with Backspace; Ctrl+D or the
//! input's end ends it too, and Ctrl+C gives nothing. Raw mode is libuv's (`setRawMode(true)`).

use std::io::IsTerminal;
#[cfg(target_os = "macos")]
use std::io::{Read, Write};

#[cfg(target_os = "macos")]
mod raw {
    /// macOS's `struct termios`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Termios {
        iflag: u64,
        oflag: u64,
        cflag: u64,
        lflag: u64,
        cc: [u8; 20],
        ispeed: u64,
        ospeed: u64,
    }

    unsafe extern "C" {
        fn tcgetattr(fd: i32, t: *mut Termios) -> i32;
        fn tcsetattr(fd: i32, when: i32, t: *const Termios) -> i32;
    }

    /// Stdin in libuv's raw mode; the mode it had, to restore.
    pub fn enter() -> Option<Termios> {
        let mut old = Termios {
            iflag: 0,
            oflag: 0,
            cflag: 0,
            lflag: 0,
            cc: [0; 20],
            ispeed: 0,
            ospeed: 0,
        };
        // SAFETY: fd 0 and a termios-sized buffer.
        if unsafe { tcgetattr(0, &mut old) } != 0 {
            return None;
        }
        let mut raw = old;
        raw.iflag &= !(0x2 | 0x100 | 0x10 | 0x20 | 0x200); // BRKINT ICRNL INPCK ISTRIP IXON
        raw.oflag |= 0x2; // ONLCR
        raw.cflag |= 0x300; // CS8
        raw.lflag &= !(0x8 | 0x100 | 0x400 | 0x80); // ECHO ICANON IEXTEN ISIG
        raw.cc[16] = 1; // VMIN
        raw.cc[17] = 0; // VTIME
        // SAFETY: as above; TCSADRAIN.
        (unsafe { tcsetattr(0, 1, &raw) } == 0).then_some(old)
    }

    pub fn leave(old: &Termios) {
        // SAFETY: restores the mode `enter` read.
        unsafe { tcsetattr(0, 1, old) };
    }
}

/// What `asks` ask for, a line each: typed at hidden prompts, or all of it piped in. `None` where a prompt
/// cannot be hidden.
pub fn given(asks: &[&str]) -> Option<String> {
    if std::io::stdin().is_terminal() {
        let typed: Option<Vec<String>> = asks.iter().map(|one| ask(one)).collect();
        return typed.map(|typed| typed.join("\n"));
    }
    let piped = crate::cli::piped::read_stdin().unwrap_or_default();
    Some(String::from_utf8_lossy(&piped).into_owned())
}

/// The typed secret; `None` where raw mode cannot be set.
pub fn ask(question: &str) -> Option<String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = question;
        None
    }
    #[cfg(target_os = "macos")]
    {
        let mut err = std::io::stderr();
        let _ = err.write_all(question.as_bytes());
        let old = raw::enter()?;
        let mut typed: Vec<u16> = Vec::new();
        let mut buf = [0u8; 1024];
        let mut stdin = std::io::stdin();
        'read: loop {
            let n = stdin.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            // Each chunk decoded alone, as `chunk.toString('utf8')` does.
            for c in String::from_utf8_lossy(&buf[..n]).chars() {
                match c {
                    '\r' | '\n' | '\u{4}' => break 'read,
                    '\u{3}' => {
                        typed.clear();
                        break 'read;
                    }
                    '\u{7f}' | '\u{8}' => {
                        typed.pop();
                    }
                    _ => typed.extend(c.encode_utf16(&mut [0; 2]).iter()),
                }
            }
        }
        raw::leave(&old);
        let _ = err.write_all(b"\n");
        // A Backspace that splits a surrogate pair leaves JS the half, U+FFFD here: decisions/key_set.rs, the
        // one reader, refuses both alike (past Latin-1, before any request), so none can tell.
        Some(String::from_utf16_lossy(&typed))
    }
}
