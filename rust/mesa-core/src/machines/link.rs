//! One call on a machine, from the CLI: an `ssh` that runs `mesa serve` there, told the call on its
//! stdin (serve/server.rs). The app keeps a connection of its own (src-tauri/src/machines).

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ExitStatus, Stdio};

use serde_json::{Value, json};

use super::store::Machine;
use crate::cli::output::Failure;

pub struct Reply {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// An open connection, whose `mesa serve` has answered.
pub struct Link {
    child: Child,
    stdin: ChildStdin,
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
        let mut child = super::ssh::command(&super::ssh::serve(machine))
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
        let ask = json!({"id": 0, "args": ["--json", "--version"]});
        // A connection that failed closed its stdin: what it said is read below.
        let _ = writeln!(stdin, "{ask}").and_then(|()| stdin.flush());
        let mut lines = BufReader::new(stdout).split(b'\n');
        let version = next(&mut lines, 0).and_then(|reply| {
            let envelope: Value = serde_json::from_str(reply["stdout"].as_str()?).ok()?;
            envelope["data"].as_str().map(str::to_owned)
        });
        let Some(version) = version else {
            drop(stdin);
            let _ = child.kill();
            let ended = child.wait().ok();
            return Err(why(machine, ended, &said.join().unwrap_or_default()));
        };
        Ok(Link {
            child,
            stdin,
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
        let request = json!({"id": 1, "args": args, "stdin": null, "ask": true});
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

    fn write(&mut self, line: &Value) -> std::io::Result<()> {
        writeln!(self.stdin, "{line}")?;
        self.stdin.flush()
    }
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
    Err(Failure::new(
        "machine_away",
        format!("Mesa on {} is being replaced: try again", machine.name),
    ))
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

/// Why no Mesa answered, in a person's words; `details.step` names what failed.
fn why(machine: &Machine, ended: Option<ExitStatus>, said: &str) -> Failure {
    let Machine {
        name,
        alias,
        profile,
    } = machine;
    let has = |text: &str| said.contains(text);
    let (code, step, message) = if has("REMOTE HOST IDENTIFICATION HAS CHANGED") {
        (
            "machine_away",
            "host",
            format!(
                "{name} is not the computer it was: its SSH key changed. If you made it anew, run ssh {alias} once and follow what it says."
            ),
        )
    } else if has("Host key verification failed") {
        (
            "machine_away",
            "host",
            format!(
                "This Mac does not know {name} yet: run ssh {alias} once in a terminal and answer yes."
            ),
        )
    } else if ended.and_then(|e| e.code()) == Some(127) || has("mesa: command not found") {
        (
            "machine_no_mesa",
            "mesa",
            format!(
                "{name} answers, but ssh {alias} mesa does not find Mesa there. Install Mesa on it, then run there: sudo ln -s ~/.local/bin/mesa /usr/local/bin/mesa"
            ),
        )
    } else if has("Permission denied") {
        (
            "machine_away",
            "ssh",
            format!(
                "{name} answers, but SSH does not let you in: check that ssh {alias} works without a password."
            ),
        )
    } else if ended.and_then(|e| e.code()).is_some_and(|code| code != 255) {
        (
            "machine_no_mesa",
            "mesa",
            format!(
                "{name} answers, but Mesa does not start there with the profile {profile}: run ssh {alias} mesa doctor"
            ),
        )
    } else {
        (
            "machine_away",
            "ssh",
            format!(
                "SSH does not answer: {name} may be off, or this Mac offline. Try ssh {alias}."
            ),
        )
    };
    // ssh's own last words, for whoever mends it; never shown as Mesa's.
    let last = said.lines().rev().find(|line| !line.trim().is_empty());
    Failure::new(code, message).with(json!({"step": step, "ssh": last}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn what_failed_is_named_by_its_step() {
        let machine = Machine::checked("tide", "tide-pool", "default").unwrap();
        let step = |code: i32, said: &str| {
            let failure = why(&machine, Some(ExitStatus::from_raw(code << 8)), said);
            failure.details.unwrap()["step"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            step(255, "ssh: connect to host x port 22: Connection refused\n"),
            "ssh"
        );
        assert_eq!(step(255, "me@x: Permission denied (publickey).\n"), "ssh");
        assert_eq!(step(255, "Host key verification failed.\n"), "host");
        assert_eq!(step(127, "bash: line 1: mesa: command not found\n"), "mesa");
        assert_eq!(step(2, "unknown option\n"), "mesa");
    }
}
