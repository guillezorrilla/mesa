//! One call of `mesa serve` (serve.ts `RunOne`): this binary again, in a process of its own,
//! as the call's caller would run it (its argv, environment and folder), with serve/served.rs telling it
//! it is served. Its stdout and stderr go to files in a private folder, so a process it leaves
//! running cannot hold the answer open; its stdin is a socket it asks on (serve/served.rs).

use std::io::{BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Where a call's stdin comes from once it asks.
pub enum Input {
    /// A stdio request's `stdin`.
    Given(String),
    /// A forwarded call's: asked of its caller (`{"stdin":true}`).
    Ask(Box<dyn FnOnce() -> Asked + Send>),
}

/// What a forwarded caller sent when asked for its stdin.
pub enum Asked {
    Text(String),
    /// `{"tooLarge":true}`: the call goes back to its caller.
    TooLarge,
    /// Anything else, or nothing: the command's stdin fails.
    Missing,
}

/// The call's end: runCli's reply, or the call handed back.
pub enum Outcome {
    Reply {
        code: u8,
        stdout: String,
        stderr: String,
        exec: Option<Vec<String>>,
    },
    Here,
}

/// Who runs a forwarded call (serve.ts `Caller`).
pub struct Caller {
    pub env: Vec<(String, String)>,
    pub cwd: String,
    pub started_at: f64,
    /// The process at the other end of its socket, when the system says.
    pub peer: Option<u32>,
}

static CALLS: AtomicU64 = AtomicU64::new(0);

/// A private folder for one call's files, removed on drop.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `argv` run as one call; `started` gets the child's pid (so a closing server can stop it).
/// One that still runs after `limit`, when its caller has given it up, is stopped. `None` when it
/// cannot start.
pub fn run(
    argv: &[String],
    caller: Option<&Caller>,
    input: Input,
    limit: Option<Duration>,
    started: impl FnOnce(u32),
) -> Option<Outcome> {
    let n = CALLS.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mesa-serve-{}-{n}-{}",
        std::process::id(),
        crate::shared::state::now_ms()
    ));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).ok()?;
    let folder = Folder(dir);
    let (out, err, reply) = (
        folder.0.join("stdout"),
        folder.0.join("stderr"),
        folder.0.join("reply"),
    );
    let (ours, theirs) = UnixStream::pair().ok()?;
    let mut command = Command::new(crate::shared::self_path::exe()?);
    command
        .args(argv)
        .stdin(Stdio::from(OwnedFd::from(theirs)))
        .stdout(std::fs::File::create(&out).ok()?)
        .stderr(std::fs::File::create(&err).ok()?);
    if let Some(caller) = caller {
        command
            .env_clear()
            .envs(caller.env.iter().map(|(k, v)| (k, v)));
        command.current_dir(&caller.cwd);
        command.env(
            crate::serve::served::STARTED,
            crate::shared::formats::js_json::number_text(caller.started_at),
        );
        command.env(
            crate::serve::served::PEER,
            caller.peer.unwrap_or(0).to_string(),
        );
    }
    command
        .env(
            crate::serve::served::MODE,
            if caller.is_some() { "socket" } else { "stdio" },
        )
        .env(crate::serve::served::REPLY, &reply);
    let mut child = command.spawn().ok()?;
    // The command's own handle on its stdin is the child's now.
    drop(command);
    started(child.id());
    let pid = child.id();
    let asks = ours.try_clone().ok()?;
    let answering = std::thread::spawn(move || answer_ask(asks, input, pid));
    let ended = match limit {
        Some(limit) => ends_within(&mut child, limit)?,
        None => None,
    };
    let stopped = limit.is_some() && ended.is_none();
    if stopped {
        crate::shared::process::terminate(pid);
        if ends_within(&mut child, Duration::from_secs(2))?.is_none() {
            let _ = child.kill();
        }
    }
    let status = match ended {
        Some(status) => status,
        None => child.wait().ok()?,
    };
    // A process the call left running may hold its stdin: the ask is over either way.
    let _ = ours.shutdown(std::net::Shutdown::Both);
    let refused = answering.join().ok().flatten();
    let text = |path: &PathBuf| {
        String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned()
    };
    let said = std::fs::read_to_string(&reply).unwrap_or_default();
    if said == crate::serve::served::HERE || matches!(refused, Some(Asked::TooLarge)) {
        return Some(Outcome::Here);
    }
    let failed = if matches!(refused, Some(Asked::Missing)) {
        // stdin() threw in runCli: the command's failure, as toFail reads a plain Error.
        Some("mesa serve: the caller sent no stdin".to_owned())
    } else if stopped && !status.success() {
        let seconds = limit.unwrap_or_default().as_secs();
        Some(format!(
            "mesa did not answer in {seconds} s and was stopped"
        ))
    } else {
        None
    };
    if let Some(message) = failed {
        return Some(if crate::cli::output::json_requested(argv) {
            let failed =
                serde_json::json!({"ok": false, "error": {"code": "internal", "message": message}});
            Outcome::Reply {
                code: 1,
                stdout: format!("{failed}\n"),
                stderr: String::new(),
                exec: None,
            }
        } else {
            Outcome::Reply {
                code: 1,
                stdout: String::new(),
                stderr: format!("{message}\n"),
                exec: None,
            }
        });
    }
    Some(Outcome::Reply {
        code: exit_code(status),
        stdout: text(&out),
        stderr: text(&err),
        exec: serde_json::from_str(&said).ok(),
    })
}

/// How `child` ended, `Some(None)` when it still runs after `limit`. It is looked at from here, so it
/// is never signalled once it was waited for and its number is another's.
fn ends_within(child: &mut Child, limit: Duration) -> Option<Option<ExitStatus>> {
    let until = Instant::now() + limit;
    let mut pause = Duration::from_millis(1);
    loop {
        if let Some(status) = child.try_wait().ok()? {
            return Some(Some(status));
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Some(None);
        }
        std::thread::sleep(pause.min(left));
        pause = (pause * 2).min(Duration::from_millis(20));
    }
}

/// Waits for the call to ask for its stdin and gives it. A caller that sent
/// none in its place stops the call (`Some` of what it sent instead).
fn answer_ask(socket: UnixStream, input: Input, pid: u32) -> Option<Asked> {
    let mut line = Vec::new();
    BufReader::new(socket.try_clone().ok()?)
        .read_until(b'\n', &mut line)
        .ok()?;
    if line != crate::serve::served::ASK {
        return None;
    }
    let text = match input {
        Input::Given(text) => text,
        Input::Ask(ask) => match ask() {
            Asked::Text(text) => text,
            other => {
                crate::shared::process::terminate(pid);
                return Some(other);
            }
        },
    };
    let mut socket = socket;
    let _ = socket.write_all(format!("{}\n{text}", text.len()).as_bytes());
    // For a second ask, which has no answer. Not the sign of the end: see `given` in serve/served.rs.
    let _ = socket.shutdown(std::net::Shutdown::Write);
    None
}

/// A status as one byte: its code, else 128 and the signal that ended it.
fn exit_code(status: ExitStatus) -> u8 {
    if let Some(code) = status.code() {
        return (code & 0xff) as u8;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return (128 + signal) as u8;
        }
    }
    1
}
