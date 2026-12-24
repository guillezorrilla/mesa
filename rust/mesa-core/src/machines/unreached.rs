//! Why a machine did not answer, read off how its `ssh` ended and what that said.

use std::process::ExitStatus;

use serde_json::json;

use super::store::{Machine, Way};
use crate::cli::output::Failure;

/// What stopped an `ssh`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Cause {
    /// It answers with another key than the known one.
    Changed,
    /// Its key is not known yet.
    Unknown,
    NoMesa,
    Denied,
    /// Mesa is there and does not start.
    Stopped,
    /// Something at the address says no.
    Refused,
    /// There is no such name.
    NoName,
    /// Nothing answers, or not to the end.
    Silent,
}

impl Cause {
    pub fn of(code: Option<i32>, said: &str) -> Cause {
        let has = |text: &str| said.contains(text);
        if has("HOST IDENTIFICATION HAS CHANGED") || has("REVOKED HOST KEY") {
            Cause::Changed
        } else if has("Host key verification failed") {
            Cause::Unknown
        } else if code == Some(127) || has("mesa: command not found") {
            Cause::NoMesa
        } else if code != Some(255) {
            // It was let in: a "Permission denied" is then of a command there.
            Cause::Stopped
        } else if has("Permission denied") || has("Too many authentication failures") {
            Cause::Denied
        } else if has("Connection refused") {
            Cause::Refused
        } else if has("Could not resolve hostname") {
            Cause::NoName
        } else {
            Cause::Silent
        }
    }

    fn id(self) -> &'static str {
        match self {
            Cause::Changed => "changed",
            Cause::Unknown => "unknown",
            Cause::NoMesa => "no-mesa",
            Cause::Denied => "denied",
            Cause::Stopped => "stopped",
            Cause::Refused => "refused",
            Cause::NoName => "no-name",
            Cause::Silent => "no-answer",
        }
    }

    fn step(self) -> &'static str {
        match self {
            Cause::Changed | Cause::Unknown => "host",
            Cause::NoMesa | Cause::Stopped => "mesa",
            _ => "ssh",
        }
    }

    pub fn failure(self, machine: &Machine) -> Failure {
        let code = match self.step() {
            "mesa" => "machine_no_mesa",
            _ => "machine_away",
        };
        Failure::new(code, self.words(machine)).with(json!({"step": self.step(), "why": self.id()}))
    }

    /// The cause in a person's words, and what to do.
    fn words(self, machine: &Machine) -> String {
        let Machine {
            name, way, profile, ..
        } = machine;
        let hand = way.by_hand();
        let host = match way {
            Way::Alias(_) => name,
            Way::Own(address) => &address.host,
        };
        let own = matches!(way, Way::Own(_));
        match self {
            Cause::Changed | Cause::Unknown if machine.google.is_some() => format!(
                "{name} did not answer with the key it had when Mesa made it. Do not go on: another computer may answer in its place. To make a new one, delete this one first with mesa machines delete {name}, as it costs money until then."
            ),
            Cause::Changed if own => format!(
                "{name} is not the computer it was: the key it answers with changed. If you made it anew, remove it from Mesa and connect again. If you did not, do not go on: another computer may answer in its place."
            ),
            Cause::Changed => format!(
                "{name} is not the computer it was: its SSH key changed. If you made it anew, run ssh {hand} once and follow what it says. If you did not, do not go on: another computer may answer in its place."
            ),
            Cause::Unknown if own => format!(
                "{name} did not answer with the key you said yes to. Remove it from Mesa and connect again."
            ),
            Cause::Unknown => format!(
                "This Mac does not know {name} yet: run ssh {hand} once in a terminal and answer yes."
            ),
            Cause::NoMesa => format!(
                "{name} answers, but has no Mesa that SSH finds. mesa machines connect {way} installs it."
            ),
            Cause::Denied if own => format!(
                "{name} answers, but does not take Mesa's key any more. mesa machines connect {way} signs in again."
            ),
            Cause::Denied => format!(
                "{name} answers, but SSH does not let you in: check that ssh {hand} works without a password."
            ),
            Cause::Stopped => format!(
                "{name} answers, but Mesa does not start there with the profile {profile}: run {} 'mesa doctor'",
                machine.terminal_by_hand()
            ),
            Cause::Refused => {
                format!("{host} refuses the connection. Is SSH on there, and is the port right?")
            }
            Cause::NoName => format!(
                "No computer is called {host}. Check the address, and that this Mac is online."
            ),
            Cause::Silent if machine.google.is_some() => format!(
                "{name} does not answer through Google's gateway. Is it on at Google, and is Mesa still signed in there? mesa machines create google --sign-in signs in again."
            ),
            Cause::Silent => {
                let port = match way {
                    Way::Own(address) => format!(" on port {}", address.port),
                    Way::Alias(_) => String::new(),
                };
                format!(
                    "{host} does not answer. Is it on, and does its firewall let this Mac in{port}?"
                )
            }
        }
    }
}

/// Why no Mesa answered, in a person's words, off how its `ssh` ended: none for one that stayed, which had
/// reached the machine; `details.step` names what failed, and `details.why` the cause.
pub(super) fn why(machine: &Machine, ended: Option<ExitStatus>, said: &str) -> Failure {
    // One that a signal ended had not said why.
    let code = ended.map_or(Some(0), |ended| Some(ended.code().unwrap_or(255)));
    let mut failure = Cause::of(code, said).failure(machine);
    // ssh's own last words, for whoever mends it; never shown as Mesa's.
    let last = said.lines().rev().find(|line| !line.trim().is_empty());
    if let Some(details) = &mut failure.details {
        details["ssh"] = json!(last);
    }
    failure
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn what_failed_is_named_by_its_step_and_its_cause() {
        let machine = Machine::checked("tide", Way::Alias("tide-pool".into()), "default").unwrap();
        let of = |ended: Option<i32>, said: &str| {
            let ended = ended.map(|code| ExitStatus::from_raw(code << 8));
            let details = why(&machine, ended, said).details.unwrap();
            let text = |key: &str| details[key].as_str().unwrap().to_owned();
            (text("step"), text("why"))
        };
        for (code, said, step, cause) in [
            (
                255,
                "ssh: connect to host x port 22: Connection refused\n",
                "ssh",
                "refused",
            ),
            (
                255,
                "ssh: connect to host x port 22: Operation timed out\n",
                "ssh",
                "no-answer",
            ),
            (
                255,
                "ssh: Could not resolve hostname x: nodename nor servname\n",
                "ssh",
                "no-name",
            ),
            (
                255,
                "me@x: Permission denied (publickey).\n",
                "ssh",
                "denied",
            ),
            (255, "Host key verification failed.\n", "host", "unknown"),
            (
                255,
                "@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @\nHost key verification failed.\n",
                "host",
                "changed",
            ),
            (
                127,
                "bash: line 1: mesa: command not found\n",
                "mesa",
                "no-mesa",
            ),
            (2, "unknown option\n", "mesa", "stopped"),
        ] {
            assert_eq!(
                of(Some(code), said),
                (step.to_owned(), cause.to_owned()),
                "{said}"
            );
        }
        assert_eq!(of(None, "").0, "mesa");
    }
}
