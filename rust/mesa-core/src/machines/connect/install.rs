//! Installing Mesa on a machine: a fixed command the person sees and says yes to, run in a terminal where they
//! type their password for `sudo` themselves. Mesa neither reads nor keeps it.

use std::process::{Command, ExitCode};

use super::stand::{At, Needs, Stop};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::link::Link;
use crate::machines::setup::{self, Seen};
use crate::machines::store::{self, Machine};
use crate::machines::unreached::Cause;
use crate::machines::{ssh, vault};
use crate::shared::process::{become_argv, run_line, shell_word};
use crate::worktrees::sizes::format_bytes;

/// What Mesa and the programs beside it take, with some to spare.
const ROOM: u64 = 1_000_000_000;

/// The oldest Ubuntu that Mesa runs on, as its installer says.
const OLDEST: f64 = 22.04;

/// How long an install that nobody watches may take.
const INSTALL_SECONDS: u64 = 600;

const LOOK: &str =
    r#"sh -c '. /etc/os-release; echo "$ID $VERSION_ID"; df -Pk "$HOME"' 2>/dev/null"#;

/// What is still to do on the machine that `link` reached, or that has no Mesa yet; none when all works.
pub(super) fn left(machine: &Machine, mut link: Option<Link>) -> Result<Option<Stop>, Failure> {
    let seen = link.as_mut().map(Seen::doctor).transpose()?;
    if seen.is_none()
        && let Some(stop) = cannot(machine)?
    {
        return Ok(Some(stop));
    }
    let command = match setup::to_install(seen.as_ref()) {
        Ok(commands) => commands.join(" && "),
        Err(message) => return Ok(Some(Stop::failed(At::Install, "newer", message))),
    };
    if !command.is_empty() {
        return Ok(Some(Stop::asks(
            At::Install,
            Needs::Install { command },
            "This one command needs your yes, as it installs programs for the whole machine. It may ask for your password there.",
        )));
    }
    if let Some(seen) = &seen {
        vault::healed(machine, seen);
    }
    Ok(None)
}

/// Why Mesa cannot be on this machine.
fn cannot(machine: &Machine) -> Result<Option<Stop>, Failure> {
    let line = ssh::run("-T", machine, LOOK);
    let ran = run_line(&line, 60, b"")
        .ok_or_else(|| Failure::internal(format!("{} did not answer", machine.name)))?;
    // How `ssh` itself ends: nobody was asked.
    if ran.code == Some(255) {
        let cause = Cause::of(ran.code, &ran.stderr);
        return Ok(Some(Stop::of(cause.failure(machine))));
    }
    let (system, free) = read(&ran.stdout);
    let name = &machine.name;
    let ubuntu = system.strip_prefix("ubuntu ").and_then(|v| v.parse().ok());
    if ubuntu.is_none_or(|version: f64| version < OLDEST) {
        let why = if ubuntu.is_some() {
            "too-old"
        } else {
            "not-ubuntu"
        };
        let system = crate::machines::link::plain(if system.is_empty() {
            "another system"
        } else {
            system
        });
        let message = format!("{name} runs {system}. Mesa needs Ubuntu 22.04 or newer there.");
        return Ok(Some(Stop::failed(At::Install, why, message)));
    }
    Ok(free.filter(|free| *free < ROOM).map(|free| {
        let message = format!(
            "{name} has no room: {} are free, and Mesa needs about 1 GB. Make room there, then try again.",
            format_bytes(free as f64)
        );
        Stop::failed(At::Install, "no-room", message)
    }))
}

/// The system and the free bytes of what `LOOK` said.
fn read(said: &str) -> (&str, Option<u64>) {
    let system = said.lines().next().unwrap_or_default().trim();
    let free = said.lines().next_back().and_then(|line| {
        let blocks: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
        blocks.checked_mul(1024)
    });
    (system, free)
}

/// Installs all that is left on a machine Mesa made, whose user needs no password for `sudo`; what stopped it,
/// if something did.
pub fn by_itself(machine: &Machine) -> Result<Option<String>, Failure> {
    let open = || match Link::open(machine) {
        Ok(link) => Ok(Some(link)),
        Err(failure) if Stop::installs(&failure) => Ok(None),
        Err(failure) => Err(failure),
    };
    let Some(stop) = left(machine, open()?)? else {
        return Ok(None);
    };
    let Some(Needs::Install { command }) = stop.needs else {
        return Ok(Some(stop.message));
    };
    // A new machine still sets itself up, and its own updates hold the lock of apt for a while.
    let whole = format!(
        "cloud-init status --wait >/dev/null 2>&1; n=0; until {{ {command}; }}; do n=$((n+1)); [ $n -lt 4 ] || exit 1; sleep 15; done"
    );
    let whole = format!("sh -c {}", shell_word(&whole));
    let ran = run_line(&ssh::run("-T", machine, &whole), INSTALL_SECONDS, b"");
    let Some(stop) = left(machine, open()?)? else {
        return Ok(None);
    };
    let last = ran.as_ref().and_then(|ran| {
        ran.stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
    });
    Ok(Some(match (stop.needs, last) {
        (Some(_), Some(last)) => format!(
            "The install did not finish. The machine said: {}",
            crate::machines::link::plain(last)
        ),
        (Some(_), None) => "The install did not finish.".to_owned(),
        (None, _) => stop.message,
    }))
}

fn line(machine: &Machine, command: &str) -> Vec<String> {
    let words = ["sh", "-c", command].map(str::to_owned);
    ssh::terminal(machine, &words)
}

/// Runs `command` in this terminal; whether it ended well.
pub(super) fn here(machine: &Machine, command: &str) -> Result<bool, Failure> {
    let line = line(machine, command);
    let status = Command::new(&line[0]).args(&line[1..]).status();
    status
        .map(|status| status.success())
        .map_err(|e| Failure::internal(format!("cannot start ssh: {e}")))
}

/// `mesa machines install`: what is left to install on a machine, in this terminal. It takes no command: the app
/// runs it in a window after a press.
pub fn run(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Installing Mesa on a machine")?;
    let machine = store::find(call.arg("name"))?;
    let link = match Link::open(&machine) {
        Ok(link) => Some(link),
        Err(failure) if Stop::installs(&failure) => None,
        Err(failure) => return Err(failure),
    };
    match left(&machine, link)? {
        None => Ok(crate::cli::output::say(
            call.json,
            &format!("{} has all it needs", machine.name),
        )),
        Some(Stop {
            needs: Some(Needs::Install { command }),
            ..
        }) => Ok(become_argv(&line(&machine, &command))),
        Some(stop) => Err(Failure::usage(stop.message)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_machine_says_its_system_and_its_room() {
        let said = "ubuntu 24.04\nFilesystem 1024-blocks Used Available Capacity Mounted on\n/dev/root 100 20 80 20% /\n";
        assert_eq!(super::read(said), ("ubuntu 24.04", Some(80 * 1024)));
        assert_eq!(super::read(""), ("", None));
    }
}
