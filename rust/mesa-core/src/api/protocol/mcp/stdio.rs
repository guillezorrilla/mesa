//! An MCP server Mesa starts for one send. The person confirms the exact command line first, and
//! the process ends with the send.
use crate::api::program::{self, Program, Silent};
use crate::api::transport::Resolved;
use serde_json::{Value, json};
use std::time::Instant;

fn reason(silent: Silent) -> String {
    match silent {
        Silent::Late => "Request timed out.",
        Silent::Ended => "The MCP server ended before it answered.",
    }
    .into()
}

pub(super) struct Server(Program);

/// The words of `stdio:<command>`, without a shell.
pub(in crate::api::protocol) fn words(url: &str) -> Result<Vec<String>, String> {
    let line = url.trim().strip_prefix("stdio:").unwrap_or_default();
    if line.contains("{{") {
        return Err("Write the command without variables. Pass values as environment rows.".into());
    }
    program::words(line).ok_or_else(|| {
        "Enter the command of the MCP server, such as stdio:port-server --quiet.".into()
    })
}

impl Server {
    pub fn start(words: &[String], request: &Resolved<'_>) -> Result<Self, String> {
        let env = request.headers.iter();
        Program::start(
            words,
            env.map(|(key, value)| (key.as_str(), value.as_str())),
        )?
        .map(Self)
        .ok_or_else(|| "Could not start the MCP server. Check the command.".into())
    }

    pub fn write(&mut self, message: &Value) -> Result<(), String> {
        self.0.write(message).map_err(reason)
    }

    /// Hand each message to `accept` until it takes the answer.
    pub fn read(
        &mut self,
        deadline: Instant,
        mut accept: impl FnMut(&str) -> Result<bool, String>,
    ) -> Result<(), String> {
        loop {
            let line = self.0.read(deadline).map_err(reason)?;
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
