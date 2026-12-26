//! A program whose stdout is read line by line as it comes, until a deadline (process.rs runs one
//! to its end): killed and waited for once dropped.

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub struct LineProcess {
    child: Child,
    lines: Receiver<String>,
    deadline: Instant,
}

impl LineProcess {
    /// `command` started with its stdout piped here, its lines read for `seconds` from now.
    pub fn start(command: &mut Command, seconds: u64) -> std::io::Result<LineProcess> {
        let mut child = command.stdout(Stdio::piped()).spawn()?;
        let (tx, lines) = mpsc::channel();
        if let Some(out) = child.stdout.take() {
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            });
        }
        let deadline = Instant::now() + Duration::from_secs(seconds);
        Ok(LineProcess {
            child,
            lines,
            deadline,
        })
    }

    /// Its stdin, when the command piped it; none once taken.
    pub fn stdin(&mut self) -> Option<ChildStdin> {
        self.child.stdin.take()
    }

    /// Its next line: `Disconnected` once its output ended, `Timeout` at the deadline.
    pub fn next_line(&self) -> Result<String, RecvTimeoutError> {
        self.lines
            .recv_timeout(self.deadline.saturating_duration_since(Instant::now()))
    }

    /// Waits for it to exit by itself.
    pub fn wait(&mut self) {
        let _ = self.child.wait();
    }
}

impl Drop for LineProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
