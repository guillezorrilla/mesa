//! `mesa machines vault`: the vault of a machine, which lives there (ADR-0050). `new` makes one, `send`
//! copies this Mac's there, `sync` keeps a copy of it here to read (vault_copy.rs), and `open` opens that. All of it is git
//! over the machine's own SSH, with no other service between.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::link;
use super::setup::Seen;
use super::store::{self, Machine};
use super::vault_copy::{self, Copy};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::vault::kept_git::{BRANCH, KeptGit};

/// The machine's vault and where its history is, both as it says.
pub(super) struct There {
    pub vault: Option<String>,
    place: String,
    /// Nothing is at `place`.
    free: bool,
    /// What git reaches the history by: where `ssh` goes and the path.
    pub address: String,
}

impl There {
    pub fn ask(machine: &Machine) -> Result<There, Failure> {
        let said = link::data(machine, &["vault", "history"])?;
        let text = |key: &str| said[key].as_str().map(str::to_owned);
        let path = |key: &str| {
            text(key)
                .filter(|path| path.starts_with('/') && !path.chars().any(char::is_control))
                .ok_or_else(|| Failure::internal(format!("{} named no {key}", machine.name)))
        };
        Ok(There {
            vault: said["vault"].as_str().map(link::plain),
            place: path("place")?,
            free: said["free"] == true,
            address: format!("{}:{}", machine.way.for_git(), path("repository")?),
        })
    }

    /// Refuses a machine that has a vault: none is written over.
    fn no_vault(&self, machine: &Machine) -> Result<(), Failure> {
        match &self.vault {
            None => Ok(()),
            Some(vault) => Err(Failure::usage(format!(
                "{} has a vault already, at {vault}: it is not changed",
                machine.name
            ))),
        }
    }
}

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let machine = store::find(call.arg("name"))?;
    match call.name.as_str() {
        "machines vault new" => new(call, &machine),
        "machines vault send" => send(call, &machine),
        "machines vault open" => open(call, &machine),
        _ => sync(call, &machine),
    }
}

fn new(call: &Call, machine: &Machine) -> Result<ExitCode, Failure> {
    made(call, machine, &empty(machine)?)
}

/// Makes an empty vault on a machine that has none; where it is.
pub(crate) fn empty(machine: &Machine) -> Result<String, Failure> {
    let there = There::ask(machine)?;
    there.no_vault(machine)?;
    link::data(machine, &["init", "--vault", &there.place])?;
    started(machine);
    Ok(there.place)
}

/// Its first steps are those of `machines setup`, so the machine opens on its sessions. Without it the
/// vault is there all the same.
fn started(machine: &Machine) {
    let _ = link::data(machine, &["config", "set", "onboarding.status", "complete"]);
}

/// Sets up what brings work back after a restart. What was done before it stays done without it, and the next
/// connect tries again.
pub(crate) fn services(machine: &Machine) {
    if !machine.skipped.iter().any(|step| step == "restart") {
        let _ = link::data(machine, &["automations", "install"]);
    }
}

/// Sets the services up on a machine that has a vault and lost them, or never got them.
pub(super) fn healed(machine: &Machine, seen: &Seen) {
    if seen.check("vault").0 && !seen.check("restart").0 {
        services(machine);
    }
}

fn made(call: &Call, machine: &Machine, vault: &str) -> Result<ExitCode, Failure> {
    services(machine);
    let text = format!("{} has its vault at {vault} now", machine.name);
    Ok(say_data(call.json, &json!({"vault": vault}), &text))
}

fn send(call: &Call, machine: &Machine) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Copying the vault to a machine")?;
    let vault = own(call)?;
    ready(machine)?;
    let mut said = format!(
        "All notes in {vault} are copied to {}. Everyone who can read that machine's disk can read them. The vault on this Mac is not changed.",
        machine.name
    );
    if let Some(company) = super::command::company() {
        said.push_str(&format!(" {company}'s rules do not apply there."));
    }
    crate::decisions::guardrail::gate::agreed(
        call,
        &said,
        "Copy it?",
        "this copies every note to the machine: pass --yes to agree",
        "nothing was copied",
    )?;
    let place = copied(call, machine)?;
    made(call, machine, &place)
}

/// This profile's vault.
fn own(call: &Call) -> Result<String, Failure> {
    let config = crate::profile::config::opened(call)?;
    let vault = config["vault"].as_str().unwrap_or_default().to_owned();
    crate::vault::scope::folder_failure(&vault)?;
    Ok(vault)
}

/// A machine that has no vault, and room for one.
fn ready(machine: &Machine) -> Result<There, Failure> {
    let there = There::ask(machine)?;
    there.no_vault(machine)?;
    match there.free {
        true => Ok(there),
        false => Err(Failure::usage(format!(
            "{} on {} is not empty: nothing was copied",
            there.place, machine.name
        ))),
    }
}

/// Copies this Mac's vault to the machine, as the person agreed; where it is there.
pub(crate) fn copied(call: &Call, machine: &Machine) -> Result<String, Failure> {
    let (vault, there) = (own(call)?, ready(machine)?);
    let folder = vault_copy::folder_of(&machine.name);
    let sent = folder.join("sent.git");
    vault_copy::locked(&folder, || {
        let git = KeptGit::open(&sent, Path::new(&vault), Some(super::ssh::for_git(machine)))?;
        git.keep(true)?;
        // The machine has no vault, so what an earlier try left there is no one's.
        git.run(&[
            "push",
            "-q",
            "--force",
            &there.address,
            &format!("HEAD:{BRANCH}"),
        ])?;
        // Only the machine's history is kept.
        std::fs::remove_dir_all(&sent)
            .map_err(|e| Failure::internal(format!("cannot remove {}: {e}", sent.display())))
    })?;
    // They are there from here on, whatever comes next.
    super::command::note(call, "machine.vault_sent", machine);
    let taken = link::data(machine, &["vault", "history", "--take"])?;
    started(machine);
    Ok(taken["vault"].as_str().unwrap_or(&there.place).to_owned())
}

fn sync(call: &Call, machine: &Machine) -> Result<ExitCode, Failure> {
    let before = Copy::read(&machine.name);
    if call.values.given("if-copied") && before.is_none() {
        return Ok(say_data(call.json, &Value::Null, "no copy is kept here"));
    }
    let copy = vault_copy::sync(machine)?;
    Ok(say_data(call.json, &copy.json(), &copy.words()))
}

/// `vault open` of the copy here, as Obsidian does not reach the vault there.
fn open(call: &Call, machine: &Machine) -> Result<ExitCode, Failure> {
    crate::shared::system::needs_mac("opening the vault in Obsidian")?;
    let copy = Copy::read(&machine.name).filter(|copy| copy.folder.is_dir());
    let Some(copy) = copy else {
        let message = format!(
            "This Mac has no copy of the vault on {0} to open yet. Settings, Machines makes one, as mesa machines vault sync {0} does.",
            machine.name
        );
        return Err(Failure::new("not_found", message));
    };
    crate::vault::obsidian::open_in(call, &copy.folder.to_string_lossy())
        .ok_or_else(|| Failure::internal("the copy could not be opened"))
}
