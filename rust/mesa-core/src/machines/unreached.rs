//! Why a machine did not answer, read off how its `ssh` ended and what that said.

use std::process::ExitStatus;

use serde_json::json;

use super::store::Machine;
use crate::cli::output::Failure;

/// Why no Mesa answered, in a person's words, off how its `ssh` ended: none for one that stayed, which had
/// reached the machine; `details.step` names what failed.
pub(super) fn why(machine: &Machine, ended: Option<ExitStatus>, said: &str) -> Failure {
    let Machine {
        name,
        alias,
        profile,
        ..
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
    } else if ended.is_none_or(|e| e.code().is_some_and(|code| code != 255)) {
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
        let stayed = why(&machine, None, "").details.unwrap();
        assert_eq!(stayed["step"], "mesa");
    }
}
