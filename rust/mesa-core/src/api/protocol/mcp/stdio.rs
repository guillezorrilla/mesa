//! An MCP server Mesa starts for one send. The person confirms the exact command line first, and
//! the process ends with the send.
use crate::api::transport::Resolved;
use crate::shared::process;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

const LIMIT: u64 = 4 << 20;
const ENDED: &str = "The MCP server ended before it answered.";

pub(super) struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
}

/// The words of `stdio:<command>`, without a shell. A variable could add words, so none may appear.
pub(in crate::api::protocol) fn words(url: &str) -> Result<Vec<String>, String> {
    let line = url.trim().strip_prefix("stdio:").unwrap_or_default();
    if line.contains("{{") {
        return Err("Write the command without variables. Pass values as environment rows.".into());
    }
    shlex::split(line)
        .filter(|words| !words.is_empty() && !words[0].is_empty())
        .ok_or_else(|| {
            "Enter the command of the MCP server, such as stdio:port-server --quiet.".into()
        })
}

impl Server {
    pub fn start(words: &[String], request: &Resolved<'_>) -> Result<Self, String> {
        let mut command = Command::new(&words[0]);
        command.args(&words[1..]).env_clear();
        for name in ["PATH", "HOME", "USER", "LANG", "TMPDIR"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        for (key, value) in &request.headers {
            command.env(key, value);
        }
        process::allowed(&command).map_err(|refused| refused.to_string())?;
        // Its log can hold credentials, so it is not read.
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Could not start the MCP server. Check the command.")?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().ok_or(ENDED)?;
        let (tx, lines) = sync_channel(16);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout.take(LIMIT))
                .lines()
                .map_while(Result::ok)
            {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            stdin,
            lines,
        })
    }

    pub fn write(&mut self, message: &Value) -> Result<(), String> {
        let stdin = self.stdin.as_mut().ok_or(ENDED)?;
        writeln!(stdin, "{message}")
            .and_then(|_| stdin.flush())
            .map_err(|_| ENDED.into())
    }

    /// Hand each message to `accept` until it takes the answer.
    pub fn read(
        &mut self,
        deadline: Instant,
        mut accept: impl FnMut(&str) -> Result<bool, String>,
    ) -> Result<(), String> {
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left).map_err(|e| match e {
                RecvTimeoutError::Timeout => "Request timed out.",
                RecvTimeoutError::Disconnected => ENDED,
            })?;
            if line.trim().is_empty() {
                continue;
            }
            if accept(&line)? {
                return Ok(());
            }
            // Mesa offers no sampling, roots or elicitation. Say so, or the server waits.
            if let Ok(asked) = serde_json::from_str::<Value>(&line)
                && asked["method"].is_string()
                && let Some(id) = asked.get("id")
            {
                self.write(&json!({"jsonrpc":"2.0","id":id,
                    "error":{"code":-32601,"message":"Not supported by this client"}}))?;
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // A closed input is how a client asks a stdio server to end.
        self.stdin = None;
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
