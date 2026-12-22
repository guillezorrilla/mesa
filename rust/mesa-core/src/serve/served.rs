//! A call `mesa serve` runs (serve/server.rs, serve/socket.rs) in a process of its own, this binary
//! again: how it answers as runCli does under the Command server (cli.ts `served`, `forwarded`).
//! The server says so in three variables this process takes and drops before anything else runs,
//! so nothing it starts sees them: the mode (`stdio`, or `socket` for a call a `mesa` start
//! forwarded), a file for what is not output (the call handed back, or the argv its caller
//! becomes), and a forwarded caller's start. Its stdin is a socket the server answers on: one
//! line asks for the caller's stdin, which comes back whole (ADR-0032's `{"stdin":true}`).

use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::OnceLock;

pub const MODE: &str = "MESA_SERVED";
pub const REPLY: &str = "MESA_SERVED_REPLY";
pub const STARTED: &str = "MESA_SERVED_STARTED";
/// What a call writes to its stdin socket to ask for its stdin.
pub const ASK: &[u8] = b"stdin\n";
/// The reply file's word for a call handed back to its caller (Command.serves, .ownProcess, or
/// a case this port leaves to the original).
pub const HERE: &str = "here";

struct Served {
    forwarded: bool,
    reply: PathBuf,
    started: Option<f64>,
}

static SERVED: OnceLock<Option<Served>> = OnceLock::new();

/// Reads and drops the variables; main's first step, before any thread starts.
pub fn take() {
    let served = std::env::var(MODE).ok().and_then(|mode| {
        Some(Served {
            forwarded: mode == "socket",
            reply: PathBuf::from(std::env::var_os(REPLY)?),
            started: std::env::var(STARTED).ok().and_then(|s| s.parse().ok()),
        })
    });
    for name in [MODE, REPLY, STARTED] {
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
        let mut input = Vec::new();
        socket.read_to_end(&mut input).ok()?;
        Some(input)
    };
    Some(ask())
}

/// runCli's refusal under the server, after a command's arguments and required flags check: a
/// command that serves is a usage error (`OwnProcess`), and a forwarded one that serves or runs
/// in its own process goes back to its caller.
pub fn refusal(name: &str, given: impl Fn(&str) -> bool, json: bool) -> Option<ExitCode> {
    let s = served()?;
    // Command.serves of packages/cli's commands.
    let serves = match name {
        "serve" | "host" | "phone serve" => true,
        "chat" => given("follow"),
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
    );
    if s.forwarded && (serves || own) && hand_back() {
        return Some(ExitCode::SUCCESS);
    }
    let message = format!("mesa serve: {name} serves; run it as its own process");
    serves.then(|| crate::cli::output::usage_error(json, &message))
}
