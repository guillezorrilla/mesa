//! A program in a terminal of its own that nobody sees, as an agent's sign-in asks for one: its output
//! as it comes, and what is typed into it. It ends, with what it started, once dropped.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

pub struct HiddenTerminal {
    child: Child,
    keys: File,
    pub output: Receiver<Vec<u8>>,
}

impl HiddenTerminal {
    pub fn start(program: &str, words: &[&str]) -> std::io::Result<HiddenTerminal> {
        let (mut ours, mut theirs) = (0, 0);
        // Wide, so that no address is broken over two lines.
        let mut size = libc::winsize {
            ws_row: 50,
            ws_col: 4000,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: openpty fills the two descriptors, and reads the size, all of which outlive it.
        let made = unsafe {
            libc::openpty(
                &mut ours,
                &mut theirs,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut size,
            )
        };
        if made != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: both were just made, and nothing else owns them.
        let (ours, theirs) = unsafe { (File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs)) };
        // SAFETY: a flag on a descriptor of ours, so what is started has no end of our side.
        unsafe {
            libc::fcntl(
                std::os::fd::AsRawFd::as_raw_fd(&ours),
                libc::F_SETFD,
                libc::FD_CLOEXEC,
            )
        };
        let mut command = Command::new(program);
        command
            .args(words)
            .env("TERM", "xterm")
            .env("NO_COLOR", "1")
            .stdin(Stdio::from(theirs.try_clone()?))
            .stdout(Stdio::from(theirs.try_clone()?))
            .stderr(Stdio::from(theirs));
        // SAFETY: only setsid and ioctl run between the fork and the exec.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn()?;
        // The other side's copies of the terminal go with the command.
        drop(command);
        let mut read = ours.try_clone()?;
        let (give, output) = channel();
        std::thread::spawn(move || {
            let mut some = [0; 4096];
            // Linux says EIO once nobody has the other side.
            while let Ok(count @ 1..) = read.read(&mut some) {
                if give.send(some[..count].to_vec()).is_err() {
                    return;
                }
            }
        });
        Ok(HiddenTerminal {
            child,
            keys: ours,
            output,
        })
    }

    /// Types `line` and Enter.
    pub fn enter(&mut self, line: &str) -> std::io::Result<()> {
        self.press(&format!("{line}\r"))
    }

    pub fn press(&mut self, keys: &str) -> std::io::Result<()> {
        self.keys.write_all(keys.as_bytes())?;
        self.keys.flush()
    }
}

impl Drop for HiddenTerminal {
    fn drop(&mut self) {
        // SAFETY: the group the child leads since setsid, before it is waited for.
        unsafe { libc::kill(-(self.child.id() as i32), libc::SIGKILL) };
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What a terminal shows of `bytes`: its colours, links and moves left out. A sequence that is not whole
/// yet hides what follows it.
pub fn shown(bytes: &[u8]) -> String {
    let mut out = Vec::new();
    let mut rest = bytes.iter().copied().peekable();
    while let Some(byte) = rest.next() {
        if byte != 0x1b {
            out.push(byte);
            continue;
        }
        match rest.next() {
            Some(b'[') => while rest.next().is_some_and(|b| !(0x40..=0x7e).contains(&b)) {},
            Some(b']') => {
                while let Some(b) = rest.next() {
                    if b == 0x07 || (b == 0x1b && rest.next_if_eq(&b'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_and_a_colour_leave_their_text() {
        let link = b"visit:\r\n\x1b]8;;https://a.example/x\x07\x1b[94mhttps://a.example/x\x1b[39m\x1b]8;;\x07\r\nPaste";
        assert_eq!(shown(link), "visit:\r\nhttps://a.example/x\r\nPaste");
        assert_eq!(shown(b"a \x1b]8;;https://a.exam"), "a ");
    }

    #[test]
    fn a_program_has_a_terminal_and_reads_what_is_typed() {
        let script = "test -t 0 && test -t 1 && echo terminal; read line; echo \"got $line\"";
        let mut hidden = HiddenTerminal::start("/bin/sh", &["-c", script]).unwrap();
        hidden.enter("tide").unwrap();
        let mut said = Vec::new();
        while let Ok(more) = hidden.output.recv() {
            said.extend(more);
        }
        let said = shown(&said);
        assert!(
            said.contains("terminal") && said.contains("got tide"),
            "{said}"
        );
    }
}
