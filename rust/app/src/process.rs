//! lib/process.ts's runner: a program in this process's environment, stdin closed, a timeout in
//! seconds. `run` gives `None` for a program that does not start, one past its timeout (killed),
//! or output that is not UTF-8; `exec` answers each as `envRunner` does, in execFile's words.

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

/// How a launched program ended: never started, killed at its timeout, or exited.
enum Launched {
    NoStart(std::io::Error),
    /// Its stderr so far.
    TimedOut(Vec<u8>),
    Done(std::process::ExitStatus, Vec<u8>, Vec<u8>),
}

/// The program run to its end or its timeout, then killed with `signal`; its output kept whole.
fn launch(
    program: &str,
    args: &[&str],
    seconds: u64,
    input: Option<&str>,
    signal: i32,
) -> Option<Launched> {
    let spawned = Command::new(program)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) => return Some(Launched::NoStart(e)),
    };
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
    let mut killed = false;
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if !killed && start.elapsed() > Duration::from_secs(seconds) {
            // SAFETY: the pid is this process's own child, not yet waited on.
            unsafe { kill(child.id() as i32, signal) };
            killed = true;
        }
        thread::sleep(Duration::from_millis(2));
    };
    let bytes = |handle: thread::JoinHandle<std::io::Result<Vec<u8>>>| handle.join().ok()?.ok();
    let (out, err) = (bytes(stdout)?, bytes(stderr)?);
    Some(if killed {
        Launched::TimedOut(err)
    } else {
        Launched::Done(status, out, err)
    })
}

/// `run`, with `input` written to its stdin (closed at once without it).
pub fn run_with(program: &str, args: &[&str], seconds: u64, input: Option<&str>) -> Option<Ran> {
    const SIGKILL: i32 = 9;
    match launch(&self::program(program), args, seconds, input, SIGKILL)? {
        Launched::Done(status, out, err) => Some(Ran {
            ok: status.success(),
            stdout: String::from_utf8(out).ok()?,
            stderr: String::from_utf8(err).ok()?,
        }),
        _ => None,
    }
}

/// A run's exit and stdout as bytes: `Some(None)` when it ran past `seconds` (killed with
/// SIGKILL); `None` when it does not start.
pub fn run_bytes(
    program: &str,
    args: &[&str],
    seconds: u64,
    input: Option<&str>,
) -> Option<Option<(bool, Vec<u8>)>> {
    const SIGKILL: i32 = 9;
    match launch(&self::program(program), args, seconds, input, SIGKILL)? {
        Launched::Done(status, out, _) => Some(Some((status.success(), out))),
        Launched::TimedOut(_) => Some(None),
        Launched::NoStart(_) => None,
    }
}

/// `envRunner`'s run: stdout, or its failure's `detail` in execFile's words (`spawn <file> ENOENT`, or
/// `Command failed: <file> <args>\n<stderr>`), its output decoded as UTF-8 with replacements. Killed
/// with SIGTERM at its timeout, as execFile kills it. `None` only when this process cannot wait
/// on the child.
pub fn exec(
    program: &str,
    args: &[&str],
    seconds: u64,
    input: Option<&str>,
) -> Option<Result<String, String>> {
    const SIGTERM: i32 = 15;
    let file = self::program(program);
    let command = || {
        let mut words = vec![file.as_str()];
        words.extend(args);
        format!("Command failed: {}\n", words.join(" "))
    };
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    Some(match launch(&file, args, seconds, input, SIGTERM)? {
        Launched::NoStart(e) => {
            let code = match e.raw_os_error() {
                Some(2) => "ENOENT",
                Some(13) => "EACCES",
                Some(8) => "ENOEXEC",
                Some(20) => "ENOTDIR",
                _ => return None,
            };
            Err(format!("spawn {file} {code}"))
        }
        Launched::TimedOut(err) => Err(command() + &text(err)),
        Launched::Done(status, out, err) => {
            let (out, err) = (text(out), text(err));
            if status.success() {
                Ok(out)
            } else {
                let shown = if !err.is_empty() {
                    err.clone()
                } else if !out.is_empty() {
                    out.clone()
                } else {
                    command()
                };
                Err(crate::schema::js_trim(&shown).to_owned())
            }
        }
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
