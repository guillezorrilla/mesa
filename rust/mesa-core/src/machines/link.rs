//! One call on a machine, from the CLI: an `ssh` that runs `mesa serve` there, told the call on its
//! stdin (serve/server.rs). The app keeps a connection of its own (src-tauri/src/machines).

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde_json::{Value, json};

use super::store::Machine;
use super::unreached::why;
use crate::cli::output::Failure;

/// How often a line is written, so that Mesa there knows this command is still here, and after how many
/// seconds without a byte it ends (serve/changes.rs).
const BEAT: Duration = Duration::from_secs(15);
const QUIET: u64 = 30 * 60;

/// What a follow does next.
pub enum Turn {
    Wait,
    Write(String),
    Stop,
}

pub struct Reply {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

type Stdin = Arc<Mutex<ChildStdin>>;

/// An open connection, whose `mesa serve` has answered.
pub struct Link {
    child: Child,
    /// Until a follow ends.
    stdin: Option<Stdin>,
    lines: std::io::Split<BufReader<std::process::ChildStdout>>,
    machine: Machine,
    /// The Mesa there.
    pub version: String,
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Link {
    /// Connects and asks for the version, so what fails later is known to have reached Mesa there.
    pub fn open(machine: &Machine) -> Result<Link, Failure> {
        let argv = super::ssh::serve(machine);
        let mut child = Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Failure::internal(format!("cannot start ssh: {e}")))?;
        let mut stdin = child.stdin.take().ok_or_else(no_pipe)?;
        let stdout = child.stdout.take().ok_or_else(no_pipe)?;
        let mut stderr = child.stderr.take().ok_or_else(no_pipe)?;
        // Read beside the replies, so a machine that says much there never stands still.
        let said = std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = stderr.read_to_end(&mut text);
            String::from_utf8_lossy(&text).into_owned()
        });
        let ask = json!({"id": 0, "args": ["--json", "--version"], "quiet": QUIET});
        // A connection that failed closed its stdin: what it said is read below.
        let _ = writeln!(stdin, "{ask}").and_then(|()| stdin.flush());
        let mut lines = BufReader::new(stdout).split(b'\n');
        let version = next(&mut lines, 0).and_then(|reply| {
            let envelope: Value = serde_json::from_str(reply["stdout"].as_str()?).ok()?;
            envelope["data"].as_str().map(plain)
        });
        let Some(version) = version else {
            drop(stdin);
            let ended = end(&mut child);
            return Err(why(machine, ended, &said.join().unwrap_or_default()));
        };
        let stdin = Arc::new(Mutex::new(stdin));
        let beaten = Arc::downgrade(&stdin);
        std::thread::spawn(move || beat(&beaten, BEAT));
        Ok(Link {
            child,
            stdin: Some(stdin),
            lines,
            machine: machine.clone(),
            version,
        })
    }

    /// Runs `args` there; `stdin` gives this process's own when the command reads it. `None` when it
    /// was handed back unrun, as Mesa there was replaced meanwhile.
    pub fn call(
        &mut self,
        args: &[String],
        stdin: impl FnOnce() -> String,
    ) -> Result<Option<Reply>, Failure> {
        let mut stdin = Some(stdin);
        // Mesa there sees only an ssh, so this says whether a person ran it (profile/person.rs).
        let person = crate::profile::person::started_this();
        let request = json!({"id": 1, "args": args, "stdin": null, "ask": true, "person": person});
        let sent = self.write(&request);
        while sent.is_ok() {
            let Some(reply) = next(&mut self.lines, 1) else {
                break;
            };
            if reply["stdin"] == true {
                let text = stdin.take().map(|read| read()).unwrap_or_default();
                let _ = self.write(&json!({"id": 1, "stdin": text}));
                continue;
            }
            if reply["here"] == true {
                return Ok(None);
            }
            let text = |key: &str| reply[key].as_str().unwrap_or_default().to_owned();
            return Ok(Some(Reply {
                code: reply["code"].as_u64().unwrap_or(1) as u8,
                stdout: text("stdout"),
                stderr: text("stderr"),
            }));
        }
        Err(Failure::new(
            "machine_lost",
            format!(
                "The connection to {} ended before it answered, so this may have run there. Look before you run it again.",
                self.machine.name
            ),
        ))
    }

    /// `call` with `--json` before `args`.
    pub fn ask(
        &mut self,
        args: &[&str],
        stdin: impl FnOnce() -> String,
    ) -> Result<Option<Reply>, Failure> {
        self.call(&json_args(args), stdin)
    }

    /// Runs `args` there and stays with it: `turn` gets each line it prints, and nothing every so
    /// often, and gives what to write to it. It ends with the command, the connection, or a `Stop`.
    pub fn follow(&mut self, args: &[String], mut turn: impl FnMut(Option<&str>) -> Turn) {
        if self
            .write(&json!({"id": 1, "args": args, "follow": true}))
            .is_err()
        {
            return;
        }
        let (lines, child) = (&mut self.lines, &mut self.child);
        let Some(stdin) = self.stdin.take() else {
            return;
        };
        std::thread::scope(|scope| {
            let (give, given) = channel();
            scope.spawn(move || {
                while let Some(reply) = next(lines, 1) {
                    let line = reply["line"].as_str().map(str::to_owned);
                    if line.is_none() || give.send(line).is_err() {
                        return;
                    }
                }
            });
            loop {
                let line = match given.recv_timeout(Duration::from_millis(100)) {
                    Ok(line) => line,
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                match turn(line.as_deref()) {
                    Turn::Wait => {}
                    Turn::Stop => break,
                    Turn::Write(text) => {
                        let line = json!({"id": 1, "input": text});
                        if say(&stdin, &line.to_string()).is_err() {
                            break;
                        }
                    }
                }
            }
            // The thread reads until the connection ends, for what ssh started too: that ends with its stdin.
            drop(stdin);
            let _ = child.kill();
        });
    }

    fn write(&mut self, line: &Value) -> std::io::Result<()> {
        let stdin = self.stdin.as_ref();
        say(
            stdin.ok_or(std::io::ErrorKind::BrokenPipe)?,
            &line.to_string(),
        )
    }
}

/// How `child`, whose stdin is closed, ends by itself; none for one that had to be ended.
fn end(child: &mut Child) -> Option<ExitStatus> {
    for _ in 0..60 {
        if let Ok(Some(ended)) = child.try_wait() {
            return Some(ended);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn say(to: &Mutex<impl Write>, line: &str) -> std::io::Result<()> {
    let mut to = to.lock().unwrap_or_else(|e| e.into_inner());
    writeln!(to, "{line}")?;
    to.flush()
}

/// Writes an empty line to `to` every so often, for as long as it is there.
fn beat(to: &Weak<Mutex<impl Write>>, every: Duration) {
    loop {
        std::thread::sleep(every);
        let Some(to) = to.upgrade() else { return };
        if say(&to, "").is_err() {
            return;
        }
    }
}

/// What `args` answers with `--json` on `machine`: its data, or its failure as this Mac's.
pub fn data(machine: &Machine, args: &[&str]) -> Result<Value, Failure> {
    read(&call(machine, &json_args(args), String::new)?)
}

fn json_args(args: &[&str]) -> Vec<String> {
    let args = std::iter::once(&"--json").chain(args);
    args.map(|w| (*w).to_owned()).collect()
}

/// The data of a `--json` reply.
pub fn read(reply: &Reply) -> Result<Value, Failure> {
    let mut envelope: Value = serde_json::from_str(&reply.stdout).unwrap_or(Value::Null);
    if envelope["ok"] == true {
        return Ok(envelope["data"].take());
    }
    let message = envelope["error"]["message"].as_str();
    let message = message.unwrap_or("the machine gave no answer Mesa can read");
    let message = plain(message);
    let there = envelope["error"]["code"].clone();
    Err(Failure::new("machine_refused", message).with(json!({"code": there})))
}

/// `args` on `machine`, sent again once when it was handed back unrun.
pub fn call(
    machine: &Machine,
    args: &[String],
    stdin: impl FnOnce() -> String,
) -> Result<Reply, Failure> {
    let mut stdin = Some(stdin);
    for _ in 0..2 {
        let read = || stdin.take().map(|read| read()).unwrap_or_default();
        if let Some(reply) = Link::open(machine)?.call(args, read)? {
            return Ok(reply);
        }
    }
    Err(replaced(&machine.name))
}

/// The machine `name` handed a call back unrun.
pub(crate) fn replaced(name: &str) -> Failure {
    let message = format!("Mesa on {name} is being replaced: try again");
    Failure::new("machine_away", message)
}

/// A machine's words without what a terminal obeys.
pub fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

fn no_pipe() -> Failure {
    Failure::internal("ssh has no pipes")
}

/// The next reply for `id`; lines that are none (a machine that greets) are passed over.
fn next(lines: &mut impl Iterator<Item = std::io::Result<Vec<u8>>>, id: u64) -> Option<Value> {
    lines
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_slice::<Value>(&line).ok())
        .find(|reply| reply["id"] == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_heard_until_it_ends() {
        let to = Arc::new(Mutex::new(Vec::new()));
        let weak = Arc::downgrade(&to);
        let beats = std::thread::spawn(move || beat(&weak, Duration::from_millis(5)));
        while to.lock().unwrap().len() < 3 {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(to.lock().unwrap().iter().all(|b| *b == b'\n'));
        drop(to);
        beats.join().unwrap();
    }
}
