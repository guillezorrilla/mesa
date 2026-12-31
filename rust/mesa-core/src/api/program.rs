//! A program the person started by its exact command line, spoken to in lines. It has their own
//! rights, a cleared environment and no shell, and ends with whoever started it.
use crate::shared::process;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel, sync_channel};
use std::time::{Duration, Instant};

const LINE: u64 = 4 << 20;

pub(super) struct Program {
    child: Child,
    /// Written by a thread of its own, as a program that does not read would block the writer.
    input: Option<Sender<String>>,
    lines: Receiver<String>,
}

/// Why no line came.
#[derive(Debug, PartialEq)]
pub(super) enum Silent {
    Late,
    Ended,
}

/// The words of a command line. A variable could add words, so none may appear.
pub(super) fn words(line: &str) -> Option<Vec<String>> {
    shlex::split(line)
        .filter(|words| !line.contains("{{") && !words.is_empty() && !words[0].is_empty())
}

impl Program {
    /// None when it could not start.
    pub fn start<'a>(
        words: &[String],
        env: impl Iterator<Item = (&'a str, &'a str)>,
    ) -> Result<Option<Self>, String> {
        let mut command = Command::new(&words[0]);
        command.args(&words[1..]).env_clear();
        for name in ["PATH", "HOME", "USER", "LANG", "TMPDIR"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command.envs(env);
        process::allowed(&command).map_err(|refused| refused.to_string())?;
        // Its log can hold credentials, so it is not read.
        let Ok(mut child) = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return Ok(None);
        };
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Ok(None);
        };
        let (input, messages) = channel::<String>();
        std::thread::spawn(move || {
            for message in messages {
                if writeln!(stdin, "{message}")
                    .and_then(|_| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let (tx, lines) = sync_channel(16);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                let read = (&mut reader).take(LINE).read_line(&mut line);
                if !read.is_ok_and(|size| size > 0 && (size as u64) < LINE)
                    || tx.send(line).is_err()
                {
                    break;
                }
            }
        });
        Ok(Some(Self {
            child,
            input: Some(input),
            lines,
        }))
    }

    pub fn write(&mut self, message: &Value) -> Result<(), Silent> {
        let input = self.input.as_ref().ok_or(Silent::Ended)?;
        input.send(message.to_string()).map_err(|_| Silent::Ended)
    }

    /// Forget what it printed without being asked.
    pub fn hush(&mut self) {
        while self.lines.try_recv().is_ok() {}
    }

    /// The next line that is not blank.
    pub fn read(&mut self, deadline: Instant) -> Result<String, Silent> {
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left).map_err(|e| match e {
                RecvTimeoutError::Timeout => Silent::Late,
                RecvTimeoutError::Disconnected => Silent::Ended,
            })?;
            if !line.trim().is_empty() {
                return Ok(line);
            }
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        // A closed input is how a client asks such a program to end.
        self.input = None;
        let asked = Instant::now();
        while asked.elapsed() < Duration::from_millis(500) {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
