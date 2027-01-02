//! A call `mesa serve` runs (serve/server.rs, serve/socket.rs) in a process of its own, this binary
//! again: how it answers as runCli does under the Command server (cli.ts `served`, `forwarded`).
//! The server says so in four variables this process takes and drops before anything else runs,
//! so nothing it starts sees them: the mode (`stdio`, or `socket` for a call a `mesa` start
//! forwarded), a file for what is not output (the call handed back, or the argv its caller
//! becomes), and a forwarded caller's start and process. Its stdin is a socket the server answers on: one
//! line asks for the caller's stdin (ADR-0032's `{"stdin":true}`), which comes back as a line with its
//! length in bytes, then whole.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::OnceLock;

pub const MODE: &str = "MESA_SERVED";
pub const REPLY: &str = "MESA_SERVED_REPLY";
pub const STARTED: &str = "MESA_SERVED_STARTED";
pub const PEER: &str = "MESA_SERVED_PEER";
/// What a call writes to its stdin socket to ask for its stdin.
pub const ASK: &[u8] = b"stdin\n";
/// The reply file's word for a call handed back to its caller (Command.serves, .ownProcess, or
/// a case this port leaves to the original).
pub const HERE: &str = "here";

struct Served {
    forwarded: bool,
    reply: PathBuf,
    started: Option<f64>,
    peer: Option<u32>,
}

static SERVED: OnceLock<Option<Served>> = OnceLock::new();

/// Reads and drops the variables; main's first step, before any thread starts.
pub fn take() {
    let served = std::env::var(MODE).ok().and_then(|mode| {
        Some(Served {
            forwarded: mode == "socket",
            reply: PathBuf::from(std::env::var_os(REPLY)?),
            started: std::env::var(STARTED).ok().and_then(|s| s.parse().ok()),
            peer: std::env::var(PEER).ok().and_then(|s| s.parse().ok()),
        })
    });
    for name in [MODE, REPLY, STARTED, PEER] {
        // SAFETY: main calls this first, while this process has one thread.
        unsafe { std::env::remove_var(name) };
    }
    let _ = SERVED.set(served);
}

fn served() -> Option<&'static Served> {
    SERVED.get()?.as_ref()
}

/// Whether `mesa serve` runs this call.
pub fn active() -> bool {
    served().is_some()
}

/// A forwarded call's `processStartedAt`: its caller's start, as `new Date(startedAt)` keeps it.
pub fn started_iso() -> Option<String> {
    Some(crate::shared::state::iso(served()?.started?.trunc() as i64))
}

/// The process that forwarded this call, 0 when its server could not tell or its Mac did not say that
/// a person ran it; `None` when none did.
pub fn peer() -> Option<u32> {
    served().and_then(|s| s.peer.or(s.forwarded.then_some(0)))
}

/// Under the server, the call handed back (`{"here":true}`): the original's, or its caller's.
pub fn hand_back() -> bool {
    served().is_some_and(|s| std::fs::write(&s.reply, HERE).is_ok())
}

/// Under the server, `argv` for the caller to become (the reply's `exec`).
pub fn exec(argv: &[String]) -> bool {
    served().is_some_and(|s| std::fs::write(&s.reply, serde_json::json!(argv).to_string()).is_ok())
}

/// Under the server, the caller's stdin, asked for once; `None` when this call is not served.
pub fn stdin() -> Option<Option<Vec<u8>>> {
    served()?;
    let ask = || {
        let mut socket = UnixStream::from(std::io::stdin().as_fd().try_clone_to_owned().ok()?);
        socket.write_all(ASK).ok()?;
        given(socket)
    };
    Some(ask())
}

/// What the server gives, by its length: macOS now and then never tells a reader that waits on a socket
/// that the other end was shut down.
fn given(socket: impl Read) -> Option<Vec<u8>> {
    let mut socket = BufReader::new(socket);
    let mut length = String::new();
    socket.read_line(&mut length).ok()?;
    let length = length.trim_end().parse().ok()?;
    let mut input = Vec::new();
    socket.take(length).read_to_end(&mut input).ok()?;
    (input.len() as u64 == length).then_some(input)
}

/// runCli's refusal under the server, after a command's arguments and required flags check: a
/// command that serves is a usage error (`OwnProcess`), and a forwarded one that serves or runs
/// in its own process goes back to its caller.
pub fn refusal(name: &str, given: impl Fn(&str) -> bool, json: bool) -> Option<ExitCode> {
    let s = served()?;
    // Command.serves of packages/cli's commands.
    let serves = match name {
        "serve" | "host" | "phone serve" | "api mock" | "api capture" => true,
        "chat" | "api protocol" => given("follow"),
        "slack serve" => !given("install") && !given("uninstall"),
        "vault mcp" | "decisions mcp" => !given("tools"),
        _ => false,
    };
    // Command.ownProcess.
    let own = matches!(
        name,
        "run"
            | "wait"
            | "check"
            | "sources connect"
            | "sign-in"
            | "company check"
            | "import"
            | "import refresh"
            | "vault capture"
            | "machines connect"
    );
    if s.forwarded && (serves || own) && hand_back() {
        return Some(ExitCode::SUCCESS);
    }
    let message = format!("mesa serve: {name} serves; run it as its own process");
    serves.then(|| crate::cli::output::usage_error(json, &message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_input_ends_by_its_length() {
        let (mut server, call) = UnixStream::pair().unwrap();
        // It stays open: a reader that waits for its end would wait for good.
        server.write_all(b"6\ntwo\nli").unwrap();
        assert_eq!(given(call).unwrap(), b"two\nli");
        assert_eq!(given(&b"0\n"[..]).unwrap(), b"");
        // A server that ended in between gave no input.
        assert!(given(&b"6\ntwo"[..]).is_none());
        assert!(given(&b""[..]).is_none());
    }
}
