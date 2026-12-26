//! Getting in to a machine Mesa has no key on: whose computer it is, then once with what the person has, to
//! leave the key made for it. Nothing stays on this Mac of a try that did not get in.

use std::path::{Path, PathBuf};

use super::stand::{At, Needs, Stop};
use crate::cli::output::Failure;
use crate::machines::own::address::Address;
use crate::machines::own::{authorized, key};
use crate::machines::ssh::{self, First};
use crate::machines::store::Machine;
use crate::machines::unreached::Cause;
use crate::shared::process::{Ran, run_line};
use crate::vault::kept_git::private_folder;

/// What the person gave with this run.
pub struct Given {
    /// The fingerprint they said yes to.
    pub trust: Option<String>,
    pub password: Option<String>,
}

/// How long one `ssh` may take.
const SECONDS: u64 = 60;

/// A folder for this run alone, gone after it.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch, Failure> {
        let id = crate::shared::formats::base64url::encode(&crate::shared::random::bytes::<12>()?);
        let folder = std::env::temp_dir().join(format!("mesa-connect-{id}"));
        private_folder(&folder)?;
        Ok(Scratch(folder))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Whose computer a machine is, by the key it answers with.
pub enum Asked {
    /// The lines of a `known_hosts`: the person said yes to them.
    Known(String),
    /// The fingerprint that waits for their yes.
    Yes(String),
    Stopped(String),
}

/// Asks a machine that lets Mesa in already for the key it answers with.
pub fn known(machine: &Machine, address: &Address, trust: Option<&str>) -> Result<Asked, Failure> {
    let scratch = Scratch::new()?;
    let given = Given {
        trust: trust.map(str::to_owned),
        password: None,
    };
    Ok(match met(machine, address, &given, &scratch.0) {
        Ok(lines) => Asked::Known(lines),
        Err(Stop {
            needs: Some(Needs::Yes { fingerprint }),
            ..
        }) => Asked::Yes(fingerprint),
        Err(stop) => Asked::Stopped(stop.message),
    })
}

/// Leaves Mesa's key on the machine; what stopped it, if something did.
pub fn enter(machine: &Machine, address: &Address, given: &Given) -> Result<Option<Stop>, Failure> {
    let scratch = Scratch::new()?;
    // A key an earlier try made is used again, with the machine's own key as it was said yes to then.
    let fresh = !key::is_there(address)?;
    let mut lines = String::new();
    let known = match fresh {
        false => key::known_hosts(address),
        true => {
            lines = match met(machine, address, given, &scratch.0) {
                Ok(lines) => lines,
                Err(stop) => return Ok(Some(stop)),
            };
            let file = scratch.0.join("known");
            std::fs::write(&file, &lines)
                .map_err(|e| Failure::internal(format!("cannot write {}: {e}", file.display())))?;
            file
        }
    };
    let first = |who, remote: &str| {
        let password = given.password.as_ref().filter(|_| who == First::Password);
        let input = password.map(|password| format!("{password}\n"));
        let line = ssh::first(address, &known, who, remote);
        run(&line, input.unwrap_or_default().as_bytes())
    };
    let who = match given.password {
        Some(_) => First::Password,
        // Many a cloud's machine takes no password, and lets the person's own key in.
        None => {
            let ran = first(First::Keys, "true")?;
            if !ran.ok {
                return Ok(Some(not_in(machine, address, First::Keys, &ran)));
            }
            First::Keys
        }
    };
    if fresh {
        key::make(address, &lines)?;
    }
    let ran = first(who, &authorized::add(&key::line(address)?))?;
    if ran.ok {
        return Ok(None);
    }
    // One that was cut off may have left the key there, so it is kept for the next try.
    if fresh && !matches!(cause(&ran), Cause::Silent | Cause::Stopped) {
        key::forget(address)?;
    }
    Ok(Some(not_in(machine, address, who, &ran)))
}

fn run(line: &[String], input: &[u8]) -> Result<Ran, Failure> {
    run_line(line, SECONDS, input)
        .ok_or_else(|| Failure::internal("ssh did not run, or did not end"))
}

fn cause(ran: &Ran) -> Cause {
    Cause::of(ran.code, &ran.stderr)
}

/// The key the computer at `address` answers with, which the person has said yes to: now, or to their own `ssh`
/// before.
fn met(
    machine: &Machine,
    address: &Address,
    given: &Given,
    scratch: &Path,
) -> Result<String, Stop> {
    let found = scratch.join("found");
    let theirs = key::theirs();
    let ran = run(&ssh::look(machine, address, &found, &theirs), b"")
        .map_err(|failure| Stop::failed(At::Reach, "no-answer", failure.message))?;
    // It lets nobody in with nothing: refused so, it has answered with its key.
    if !ran.ok && cause(&ran) != Cause::Denied {
        return Err(match cause(&ran) {
            Cause::Changed => changed(address),
            other => stopped(machine, other),
        });
    }
    let new = std::fs::read_to_string(&found).unwrap_or_default();
    if new.is_empty() {
        return key::known_to_them(address, &theirs).ok_or_else(|| {
            let message = format!("{} gave no key that Mesa can read.", address.host);
            Stop::failed(At::Trust, "unknown", message)
        });
    }
    let print = key::fingerprint(&new).unwrap_or_default();
    match &given.trust {
        Some(trusted) if *trusted == print => Ok(new),
        Some(_) => Err(other_key(address)),
        None => Err(Stop::asks(
            At::Trust,
            Needs::Yes { fingerprint: print },
            "First time here. If somebody gave you its fingerprint, compare it:",
        )),
    }
}

/// The computer's key is not the one the person's own `known_hosts` has.
fn changed(address: &Address) -> Stop {
    let message = format!(
        "{0} is not the computer this Mac knew: the key it answers with changed. If you made it anew, run ssh-keygen -R '{1}' in Terminal and try again. If you did not, do not go on: another computer may answer in its place.",
        address.host,
        address.known_as()
    );
    Stop::failed(At::Trust, "changed", message)
}

fn other_key(address: &Address) -> Stop {
    let message = format!(
        "{} answered with another key than the one you said yes to. Nothing was sent to it. Start again, and compare the fingerprint.",
        address.host
    );
    Stop::failed(At::Trust, "changed", message)
}

fn stopped(machine: &Machine, cause: Cause) -> Stop {
    Stop::of(cause.failure(machine))
}

/// Why `who` did not get in, or what it takes to.
fn not_in(machine: &Machine, address: &Address, who: First, ran: &Ran) -> Stop {
    let cause = cause(ran);
    // The ways in it named: `Permission denied (publickey,password).`
    let ways = ran.stderr.rsplit_once("Permission denied (");
    let password = ways.is_none_or(|(_, ways)| {
        let ways = ways.split(')').next().unwrap_or_default();
        ways.split(',').any(|way| way == "password")
    });
    match (cause, who) {
        (Cause::Changed | Cause::Unknown, _) => other_key(address),
        (Cause::Denied, _) if !password => Stop::failed(
            At::SignIn,
            "no-password",
            format!(
                "{} takes no password over SSH, and none of this Mac's keys. If you have a key for it, put the machine in your SSH config, and give its name there.",
                machine.name
            ),
        ),
        (Cause::Denied, First::Keys) => {
            Stop::asks(At::SignIn, Needs::Password, "Your password on that machine")
        }
        (Cause::Denied, First::Password) => Stop {
            why: Some("wrong-password".to_owned()),
            ..Stop::asks(
                At::SignIn,
                Needs::Password,
                "That password was not taken. Try again.",
            )
        },
        (Cause::NoMesa | Cause::Stopped, _) => Stop::failed(
            At::SignIn,
            "stopped",
            format!(
                "{} let you in, but Mesa's key could not be put in ~/.ssh/authorized_keys there. Is there room on it, and is that file yours?",
                machine.name
            ),
        ),
        _ => stopped(machine, cause),
    }
}
