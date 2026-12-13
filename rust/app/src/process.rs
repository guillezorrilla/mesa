//! lib/process.ts's runner: a program in this process's environment, stdin closed, a timeout in
//! seconds. A program that does not start, one past its timeout (killed), or output that is not
//! UTF-8 is `None`, for the original to report.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub struct Ran {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    /// A failed run's `detail`: `(stderr || stdout).trim()`; `None` when both are empty (core
    /// then says execFile's own message).
    pub fn detail(&self) -> Option<&str> {
        let text = if self.stderr.is_empty() {
            &self.stdout
        } else {
            &self.stderr
        };
        Some(text.trim()).filter(|t| !t.is_empty())
    }
}

/// A tool core calls by absolute path (`/usr/bin/osascript`), or in a debug build its scripted
/// stand-in `$MESA_TEST_BIN/<name>` when that is set; a release build always runs the tool.
fn stand_in(program: &str) -> std::ffi::OsString {
    #[cfg(debug_assertions)]
    if program.starts_with('/')
        && let Some(dir) = std::env::var_os("MESA_TEST_BIN")
        && let Some(name) = std::path::Path::new(program).file_name()
    {
        return std::path::Path::new(&dir).join(name).into_os_string();
    }
    program.into()
}

pub fn run(program: &str, args: &[&str], seconds: u64) -> Option<Ran> {
    run_input(program, args, seconds, None)
}

/// `run` with `input` on the program's stdin (the runner's `{ input }`).
pub fn run_input(program: &str, args: &[&str], seconds: u64, input: Option<&[u8]>) -> Option<Ran> {
    spawn(Command::new(stand_in(program)).args(args), seconds, input)
}

/// `run` in folder `cwd`, with the variables `unset` left out of its environment.
pub fn run_in(
    program: &str,
    args: &[String],
    seconds: u64,
    cwd: &str,
    unset: &[String],
) -> Option<Ran> {
    let mut command = Command::new(stand_in(program));
    command.args(args).current_dir(cwd);
    for name in unset {
        command.env_remove(name);
    }
    spawn(&mut command, seconds, None)
}

fn spawn(command: &mut Command, seconds: u64, input: Option<&[u8]>) -> Option<Ran> {
    let stdin = if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    };
    let mut child = command
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    if let Some(input) = input {
        use std::io::Write;
        let mut pipe = child.stdin.take()?;
        let input = input.to_vec();
        // Written on its own thread, as a big text would fill the pipe before tmux reads it.
        thread::spawn(move || pipe.write_all(&input));
    }
    // Output past a pipe's buffer would stall the wait: each is read on its own thread.
    let read = |mut pipe: Box<dyn Read + Send>| {
        thread::spawn(move || {
            let mut out = Vec::new();
            pipe.read_to_end(&mut out).map(|_| out)
        })
    };
    let stdout = read(Box::new(child.stdout.take()?));
    let stderr = read(Box::new(child.stderr.take()?));
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(seconds) {
            let _ = child.kill();
            return None;
        }
        thread::sleep(Duration::from_millis(2));
    };
    let text = |handle: thread::JoinHandle<std::io::Result<Vec<u8>>>| {
        String::from_utf8(handle.join().ok()?.ok()?).ok()
    };
    Some(Ran {
        ok: status.success(),
        stdout: text(stdout)?,
        stderr: text(stderr)?,
    })
}

/// `shellWord`: one POSIX shell word, single-quoted.
pub fn shell_word(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}
