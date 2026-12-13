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

pub fn run(program: &str, args: &[&str], seconds: u64) -> Option<Ran> {
    run_with(program, args, seconds, None)
}

/// The program a call names: a debug build given `MESA_TEST_BIN=<dir>` runs `<dir>/<name>` for an
/// absolute path, so a twin test never reaches /usr/bin/osascript and the like. Release builds
/// ignore it.
pub fn program(path: &str) -> String {
    #[cfg(debug_assertions)]
    if let (Some(dir), Some(name)) = (std::env::var_os("MESA_TEST_BIN"), path.strip_prefix('/')) {
        let name = name.rsplit('/').next().unwrap_or(name);
        return format!("{}/{name}", dir.to_string_lossy());
    }
    path.to_owned()
}

/// `run`, with `input` written to its stdin (closed at once without it).
pub fn run_with(program: &str, args: &[&str], seconds: u64, input: Option<&str>) -> Option<Ran> {
    let mut child = Command::new(self::program(program))
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    // Output past a pipe's buffer would stall the wait: each is read on its own thread.
    let read = |mut pipe: Box<dyn Read + Send>| {
        thread::spawn(move || {
            let mut out = Vec::new();
            pipe.read_to_end(&mut out).map(|_| out)
        })
    };
    if let Some(text) = input {
        use std::io::Write;
        let mut stdin = child.stdin.take()?;
        let text = text.to_owned();
        // A child that exits without reading its input is no error of the run's (EPIPE).
        thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
    }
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

unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

/// The CLI's `processAlive`: `process.kill(pid, 0)` succeeds, or fails only for want of
/// permission (EPERM); a pid outside int32 is refused, so dead.
pub fn alive(pid: f64) -> bool {
    if pid.fract() != 0.0 || pid < f64::from(i32::MIN) || pid > f64::from(i32::MAX) {
        return false;
    }
    // SAFETY: kill with signal 0 sends nothing; it only checks the pid.
    if unsafe { kill(pid as i32, 0) } == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(1)
}
