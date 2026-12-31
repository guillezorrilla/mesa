//! lib/process.ts's runner: a program in this process's environment, stdin closed, a timeout in
//! seconds, its output decoded as UTF-8 with replacements. `run` gives `None` for a program that
//! does not start or one past its timeout (killed); `exec` answers each as `envRunner` does, in
//! execFile's words.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub struct Ran {
    pub ok: bool,
    /// None for one that a signal ended.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    /// execFile's own message for a failed run: `Command failed: <file> <args>`.
    pub failed: String,
}

impl Ran {
    /// A failed run's `detail`: `(stderr || stdout || error.message).trim()`, always `Some`.
    pub fn detail(&self) -> Option<&str> {
        let text = if !self.stderr.is_empty() {
            &self.stderr
        } else if !self.stdout.is_empty() {
            &self.stdout
        } else {
            &self.failed
        };
        Some(crate::shared::formats::schema::js_trim(text))
    }
}

/// execFile's error message for `program` run with `args` that failed with no stderr.
pub fn command_failed(program: &str, args: &[&str]) -> String {
    format!(
        "Command failed: {}\n",
        [&[program], args].concat().join(" ")
    )
}

pub fn run(program: &str, args: &[&str], seconds: u64) -> Option<Ran> {
    run_input(program, args, seconds, None)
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

const SIGKILL: i32 = 9;

/// How a launched program ended: never started, killed at its timeout, or exited.
pub(crate) enum Launched {
    NoStart(std::io::Error),
    /// Captured stdout and stderr, if their pipes closed after cancellation.
    TimedOut(Vec<u8>, Vec<u8>),
    Done(std::process::ExitStatus, Vec<u8>, Vec<u8>),
}

/// Refuses a program the Managed config keeps Mesa from running (profile/managed/rules.rs).
pub(crate) fn allowed(command: &Command) -> std::io::Result<()> {
    let words = std::iter::once(command.get_program()).chain(command.get_args());
    let words: Vec<_> = words.map(|word| word.to_string_lossy()).collect();
    let words: Vec<&str> = words.iter().map(|word| &**word).collect();
    crate::profile::managed::rules::program(words[0], &words[1..])
        .map_err(|refused| std::io::Error::other(refused.message))
}

/// The command run to its end or its timeout, then killed with `signal`; its output kept whole.
fn launch(
    command: &mut Command,
    seconds: u64,
    input: Option<&[u8]>,
    signal: i32,
) -> Option<Launched> {
    launch_reading(command, seconds, input, signal, u64::MAX, &|| false, false)
}

/// `launch` that keeps at most `most` bytes of its output: past them its pipe closes, which ends it.
/// Once `stopped` says so it is killed as at its timeout.
fn launch_reading(
    command: &mut Command,
    seconds: u64,
    input: Option<&[u8]>,
    signal: i32,
    most: u64,
    stopped: &dyn Fn() -> bool,
    group: bool,
) -> Option<Launched> {
    if let Err(refused) = allowed(command) {
        return Some(Launched::NoStart(refused));
    }
    if group {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let spawned = command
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
            pipe.by_ref().take(most).read_to_end(&mut out).map(|_| out)
        })
    };
    if let Some(input) = input {
        use std::io::Write;
        let mut stdin = child.stdin.take()?;
        let input = input.to_vec();
        // Written on its own thread, as a big text would fill the pipe before tmux reads it; a
        // child that exits without reading its input is no error of the run's (EPIPE).
        thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
    }
    let stdout = read(Box::new(child.stdout.take()?));
    let stderr = read(Box::new(child.stderr.take()?));
    let start = Instant::now();
    let mut killed = false;
    let status = loop {
        // A background check may hold the pipes after its shell exits. Keep the group leader unreaped until EOF.
        if (!group || (stdout.is_finished() && stderr.is_finished()))
            && let Some(status) = child.try_wait().ok()?
        {
            break status;
        }
        if !killed && (start.elapsed() > Duration::from_secs(seconds) || stopped()) {
            if signal == SIGKILL {
                if group {
                    // SAFETY: the unreaped child leads this private process group.
                    unsafe { kill(-(child.id() as i32), SIGKILL) };
                } else {
                    let _ = child.kill();
                }
                let _ = child.wait();
                // A check redirects both streams to stdout. An escaped child may still hold it open.
                let until = Instant::now() + Duration::from_millis(100);
                while !(stdout.is_finished() && stderr.is_finished()) && Instant::now() < until {
                    thread::sleep(Duration::from_millis(2));
                }
                let captured = |pipe: thread::JoinHandle<std::io::Result<Vec<u8>>>| {
                    if pipe.is_finished() {
                        pipe.join().ok().and_then(Result::ok).unwrap_or_default()
                    } else {
                        Vec::new()
                    }
                };
                return Some(Launched::TimedOut(captured(stdout), captured(stderr)));
            }
            // SAFETY: the pid is this process's own child, not yet waited on.
            unsafe { kill(child.id() as i32, signal) };
            killed = true;
        }
        thread::sleep(Duration::from_millis(2));
    };
    let bytes = |handle: thread::JoinHandle<std::io::Result<Vec<u8>>>| handle.join().ok()?.ok();
    let (out, err) = (bytes(stdout)?, bytes(stderr)?);
    Some(if killed {
        Launched::TimedOut(out, err)
    } else {
        Launched::Done(status, out, err)
    })
}

/// `run` with `input` on the program's stdin (the runner's `{ input }`; closed at once without it).
pub fn run_input(program: &str, args: &[&str], seconds: u64, input: Option<&[u8]>) -> Option<Ran> {
    let mut command = Command::new(self::program(program));
    command.args(args);
    ran(
        launch(&mut command, seconds, input, SIGKILL)?,
        command_failed(program, args),
    )
}

/// `/bin/sh -c line` with `env` set beside this process's environment and `input` on its stdin;
/// `None` when it does not start or outlives `seconds` (killed).
pub fn shell(line: &str, seconds: u64, env: &[(&str, &str)], input: &[u8]) -> Option<Ran> {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", line]).envs(env.iter().copied());
    ran(
        launch(&mut command, seconds, Some(input), SIGKILL)?,
        command_failed("/bin/sh", &["-c", line]),
    )
}

/// `run_input` with `env` set on the program's environment.
pub fn run_input_env(
    program: &str,
    args: &[&str],
    seconds: u64,
    input: &[u8],
    env: &[(&str, &str)],
) -> Option<Ran> {
    let mut command = Command::new(self::program(program));
    command.args(args).envs(env.iter().copied());
    ran(
        launch(&mut command, seconds, Some(input), SIGKILL)?,
        command_failed(program, args),
    )
}

/// A command line as its words, with `input` on its stdin.
pub fn run_line(words: &[String], seconds: u64, input: &[u8]) -> Option<Ran> {
    let args: Vec<&str> = words.iter().skip(1).map(String::as_str).collect();
    run_input(words.first()?, &args, seconds, Some(input))
}

/// `run` in folder `cwd`, with the variables `unset` left out of its environment and `env` added.
pub fn run_in(
    program: &str,
    args: &[String],
    seconds: u64,
    cwd: &str,
    unset: &[String],
    env: &[(&str, &str)],
) -> Option<Ran> {
    let mut command = Command::new(self::program(program));
    command.args(args).current_dir(cwd);
    for name in unset {
        command.env_remove(name);
    }
    command.envs(env.iter().copied());
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    ran(
        launch(&mut command, seconds, None, SIGKILL)?,
        command_failed(program, &words),
    )
}

pub(crate) const OUTPUT_OVERFLOW: &str = "output exceeded 64 MB";

/// A preview command and its subprocesses share cancellation and timeout.
pub(crate) fn run_group(
    name: &str,
    args: &[&str],
    seconds: u64,
    cwd: &str,
    stopped: &dyn Fn() -> bool,
) -> Option<Ran> {
    if stopped() {
        return None;
    }
    const LIMIT: u64 = 64 * 1024 * 1024;
    let mut cmd = Command::new(program(name));
    cmd.args(args).current_dir(cwd);
    let launched = launch_reading(&mut cmd, seconds, None, SIGKILL, LIMIT + 1, stopped, true)?;
    if let Launched::TimedOut(out, _) = launched {
        return Some(Ran {
            ok: false,
            code: None,
            stdout: String::from_utf8_lossy(&out).into_owned(),
            stderr: String::new(),
            failed: format!("{name} did not answer within {seconds} s"),
        });
    }
    if let Launched::Done(_, out, err) = &launched
        && (out.len() + err.len()) as u64 > LIMIT
    {
        return Some(Ran {
            ok: false,
            code: None,
            stdout: String::from_utf8_lossy(&out[..out.len().min(LIMIT as usize)]).into_owned(),
            stderr: OUTPUT_OVERFLOW.into(),
            failed: command_failed(name, args),
        });
    }
    ran(launched, command_failed(name, args))
}

/// A run that exited, its output decoded as execFile decodes it; anything else is `None`.
fn ran(launched: Launched, failed: String) -> Option<Ran> {
    match launched {
        Launched::Done(status, out, err) => Some(Ran {
            ok: status.success(),
            code: status.code(),
            stdout: String::from_utf8_lossy(&out).into_owned(),
            stderr: String::from_utf8_lossy(&err).into_owned(),
            failed,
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
    run_bytes_at_most(program, args, seconds, input, u64::MAX)
}

/// `run_bytes` for a program whose output may have no end: one that says more than `most` bytes fails.
pub fn run_bytes_at_most(
    program: &str,
    args: &[&str],
    seconds: u64,
    input: Option<&str>,
    most: u64,
) -> Option<Option<(bool, Vec<u8>)>> {
    let mut command = Command::new(self::program(program));
    bytes_of(command.args(args), seconds, input, most)
}

/// `run_bytes` with nothing of this process's environment.
pub fn run_bytes_bare(
    program: &str,
    args: &[&str],
    seconds: u64,
    input: Option<&str>,
) -> Option<Option<(bool, Vec<u8>)>> {
    let mut command = Command::new(self::program(program));
    bytes_of(command.args(args).env_clear(), seconds, input, u64::MAX)
}

/// A bounded binary reply with separate diagnostics and cooperative cancellation.
pub(crate) fn capture_until(
    command: &mut Command,
    seconds: u64,
    input: Option<&str>,
    most: u64,
    stopped: &dyn Fn() -> bool,
) -> Option<Launched> {
    launch_reading(
        command,
        seconds,
        input.map(str::as_bytes),
        SIGKILL,
        most,
        stopped,
        false,
    )
}

pub(crate) fn bytes_of(
    command: &mut Command,
    seconds: u64,
    input: Option<&str>,
    most: u64,
) -> Option<Option<(bool, Vec<u8>)>> {
    match capture_until(command, seconds, input, most, &|| false)? {
        Launched::Done(status, out, _) => Some(Some((status.success(), out))),
        Launched::TimedOut(..) => Some(None),
        Launched::NoStart(_) => None,
    }
}

/// How a program read line by line ended.
pub enum Lines {
    /// Its exit code, none when a signal ended it, and its stderr.
    Ended(Option<i32>, String),
    /// It ran past its seconds, and was killed.
    TimedOut,
    /// `stopped` said so, and it was killed.
    Stopped,
}

/// Runs `program` and gives `line` each line of its output as it comes, so no more than one is held.
/// `stopped` is asked again and again, whether or not there is output.
pub fn run_lines(
    program: &str,
    args: &[&str],
    seconds: u64,
    stopped: &(dyn Fn() -> bool + Sync),
    line: &mut dyn FnMut(&[u8]),
) -> std::io::Result<Lines> {
    use std::io::{BufRead, BufReader};
    use std::sync::atomic::{AtomicBool, Ordering};
    const LOOK: Duration = Duration::from_millis(50);
    let mut command = Command::new(self::program(program));
    command.args(args);
    allowed(&command)?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let pid = child.id() as i32;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let over = AtomicBool::new(false);
    let (read, killed, said) = thread::scope(|scope| {
        let watch = scope.spawn(|| {
            let start = Instant::now();
            while !over.load(Ordering::Acquire) {
                let ended = match stopped() {
                    true => Lines::Stopped,
                    false if start.elapsed() > Duration::from_secs(seconds) => Lines::TimedOut,
                    false => {
                        thread::park_timeout(LOOK);
                        continue;
                    }
                };
                // SAFETY: the pid is this process's own child, not waited on before this ends.
                unsafe { kill(pid, SIGKILL) };
                return Some(ended);
            }
            None
        });
        let said = scope.spawn(|| {
            let mut said = Vec::new();
            err.map(|mut err| err.read_to_end(&mut said));
            String::from_utf8_lossy(&said).into_owned()
        });
        let each = || {
            let mut out = BufReader::new(out.into_iter().next().ok_or(std::io::ErrorKind::Other)?);
            let mut held = Vec::new();
            while out.read_until(b'\n', &mut held)? > 0 {
                line(held.strip_suffix(b"\n").unwrap_or(&held));
                held.clear();
            }
            Ok::<(), std::io::Error>(())
        };
        let read = each();
        over.store(true, Ordering::Release);
        watch.thread().unpark();
        let killed = watch.join().unwrap_or_default();
        (read, killed, said.join().unwrap_or_default())
    });
    let status = child.wait()?;
    if let Some(killed) = killed {
        return Ok(killed);
    }
    read?;
    Ok(Lines::Ended(status.code(), said))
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
    Some(match exec_at(program, args, seconds, input, None)? {
        Outcome::Done(out) => Ok(out),
        Outcome::Missing(detail) | Outcome::TimedOut(detail) | Outcome::Failed(detail) => {
            Err(detail)
        }
    })
}

/// Starts `program` in folder `cwd` and leaves it running: one still there after a moment has
/// started, one that ended badly by then says why. Its stderr is a file with no name, as a pipe
/// would break under it once this process ends.
pub fn start(program: &str, args: &[&str], cwd: &str) -> Result<(), String> {
    use std::io::Seek;
    use std::os::unix::process::CommandExt;
    const MOMENT: Duration = Duration::from_secs(2);
    let file = self::program(program);
    let words = |e: std::io::Error| format!("{file}: {e}");
    let path = std::env::temp_dir().join(format!("mesa-start-{}", std::process::id()));
    let mut said = std::fs::File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(words)?;
    let _ = std::fs::remove_file(&path);
    let mut command = Command::new(&file);
    command
        .args(args)
        .current_dir(cwd)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(said.try_clone().map_err(words)?);
    allowed(&command).map_err(|refused| refused.to_string())?;
    let mut child = command.spawn().map_err(words)?;
    let start = Instant::now();
    while start.elapsed() < MOMENT {
        match child.try_wait().map_err(words)? {
            Some(status) if status.success() => return Ok(()),
            Some(_) => {
                let mut why = String::new();
                let _ = said.rewind().and_then(|()| said.read_to_string(&mut why));
                let why = why.trim();
                return Err(if why.is_empty() {
                    command_failed(&file, args)
                } else {
                    why.to_owned()
                });
            }
            None => thread::sleep(Duration::from_millis(5)),
        }
    }
    Ok(())
}

/// How an `envRunner` run ended, as its `reason`, each failure with its `detail`.
pub enum Outcome {
    Done(String),
    Missing(String),
    TimedOut(String),
    Failed(String),
}

/// `exec` in folder `cwd` when given, with the run's `reason` kept.
pub fn exec_at(
    program: &str,
    args: &[&str],
    seconds: u64,
    input: Option<&str>,
    cwd: Option<&str>,
) -> Option<Outcome> {
    exec_with(program, args, seconds, input, cwd, &[], &|| false)
}

/// `exec_at` with `env` set on the program's environment, ended as at its timeout once `stopped` says so.
pub fn exec_with(
    program: &str,
    args: &[&str],
    seconds: u64,
    input: Option<&str>,
    cwd: Option<&str>,
    env: &[(&str, &str)],
    stopped: &dyn Fn() -> bool,
) -> Option<Outcome> {
    const SIGTERM: i32 = 15;
    let file = self::program(program);
    let command = || command_failed(&file, args);
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    let mut cmd = Command::new(&file);
    cmd.args(args).envs(env.iter().copied());
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    Some(
        match launch_reading(
            &mut cmd,
            seconds,
            input.map(str::as_bytes),
            SIGTERM,
            u64::MAX,
            stopped,
            false,
        )? {
            Launched::NoStart(e) if e.raw_os_error().is_none() => Outcome::Failed(e.to_string()),
            Launched::NoStart(e) => {
                let code = match e.raw_os_error() {
                    Some(2) => "ENOENT",
                    Some(13) => "EACCES",
                    Some(8) => "ENOEXEC",
                    Some(20) => "ENOTDIR",
                    _ => return None,
                };
                let detail = format!("spawn {file} {code}");
                if code == "ENOENT" {
                    Outcome::Missing(detail)
                } else {
                    Outcome::Failed(detail)
                }
            }
            Launched::TimedOut(_, err) => Outcome::TimedOut(command() + &text(err)),
            Launched::Done(status, out, err) => {
                let (out, err) = (text(out), text(err));
                if status.success() {
                    Outcome::Done(out)
                } else {
                    let shown = if !err.is_empty() {
                        err.clone()
                    } else if !out.is_empty() {
                        out.clone()
                    } else {
                        command()
                    };
                    Outcome::Failed(crate::shared::formats::schema::js_trim(&shown).to_owned())
                }
            }
        },
    )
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

/// A command's `exec` (mesa.ts): this process becomes `argv`; exit 1 with the reason when it
/// cannot start.
pub fn become_argv(argv: &[String]) -> std::process::ExitCode {
    // Under `mesa serve`, the caller becomes it (the reply's exec).
    if crate::serve::served::exec(argv) {
        return std::process::ExitCode::SUCCESS;
    }
    eprintln!("{}", replace_with(argv));
    std::process::ExitCode::from(1)
}

/// `child.kill()`: SIGTERM to `pid`, which may have ended already.
pub fn terminate(pid: u32) {
    // SAFETY: a signal to a pid this process started; a gone one only fails.
    unsafe { kill(pid as i32, 15) };
}

/// mesa.ts's `exec`: what was said flushed, then this process replaced by `argv` through
/// /usr/bin/env, which finds it on PATH; back only when that cannot start.
fn replace_with(argv: &[String]) -> std::io::Error {
    use std::io::Write;
    use std::os::unix::process::CommandExt;
    let _ = std::io::stdout().flush();
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    if let Some((program, args)) = words.split_first()
        && let Err(refused) = crate::profile::managed::rules::program(program, args)
    {
        return std::io::Error::other(refused.message);
    }
    Command::new("/usr/bin/env").arg0("env").args(argv).exec()
}

#[cfg(test)]
mod ran_tests {
    use super::*;

    #[test]
    fn a_failed_run_that_said_nothing_gives_execfiles_message() {
        let ran = run("/usr/bin/false", &["a  b"], 5).unwrap_or_else(|| panic!("false ran"));
        assert_eq!(ran.detail(), Some("Command failed: /usr/bin/false a  b"));
    }

    #[test]
    fn output_that_is_not_utf8_reads_with_replacements() {
        let ran = run(
            "/bin/sh",
            &["-c", "printf 'A\\360\\237\\230B\\377' >&2; exit 3"],
            5,
        )
        .unwrap_or_else(|| panic!("sh ran"));
        assert_eq!(ran.detail(), Some("A\u{FFFD}B\u{FFFD}"));
    }
}

#[cfg(test)]
mod tests {
    use super::run_bytes_at_most;

    #[test]
    fn output_without_end_ends_at_its_limit() {
        let (ok, out) = run_bytes_at_most("/usr/bin/yes", &[], 20, None, 1000)
            .flatten()
            .unwrap();
        assert!(!ok);
        assert_eq!(out.len(), 1000);
    }
}
