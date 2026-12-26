//! What a person's Continue does for the company's record: makes the profile it is collected from when the
//! Mac has none, and turns on the scheduler that sends it.

use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

use super::told::{Record, profiles};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Mesa itself on `profile`: its answer, or why it gave none.
fn mesa(profile: &str, args: &[&str]) -> Result<Value, Failure> {
    let me = crate::shared::self_path::me().unwrap_or_default();
    let [program, before @ ..] = &me[..] else {
        return Err(Failure::internal("Mesa does not find itself"));
    };
    let ran = Command::new(program)
        .args(before)
        .args(["--profile", profile])
        .args(args)
        .arg("--json")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Failure::internal(e.to_string()))?;
    let said: Value = serde_json::from_slice(&ran.stdout).unwrap_or_default();
    match ran.status.success() {
        true => Ok(said),
        false => Err(Failure::internal(
            said["error"]["message"]
                .as_str()
                .unwrap_or("Mesa could not finish this")
                .to_owned(),
        )),
    }
}

/// The option that gives the profile to make its vault: a new one, or the folder there already when it is
/// empty or Mesa's own and no other profile uses it.
fn vault(call: &Call, name: &str) -> Result<String, Failure> {
    let path = crate::profile::init::suggested_vault(name);
    let folder = Path::new(&path);
    if std::fs::symlink_metadata(folder).is_err() {
        return Ok("--new-vault".to_owned());
    }
    let mut others = crate::profile::profiles::vaults(call).into_iter();
    let why = match others.find(|(_, vault)| vault == folder) {
        Some((other, _)) => {
            format!("is the vault of the profile {other}. Give {other} another one")
        }
        None if crate::receipts::write::mesas_own(folder) == Some(true) => {
            return Ok(format!("--vault={path}"));
        }
        None => "is there already, with files that are not Mesa's. Move or rename it".to_owned(),
    };
    Err(Failure::usage(format!(
        "Mesa keeps the notes of the {name} profile in {path}, which {why}, then continue. Nothing in it was changed."
    )))
}

/// The profile to make, the ones whose scheduler is off, and the ones that send already.
#[derive(Default)]
pub(super) struct ToDo {
    make: Option<String>,
    turn_on: Vec<String>,
    on: Vec<String>,
}

impl ToDo {
    pub fn of(record: Option<&Record>, is_on: impl Fn(&str) -> bool) -> ToDo {
        let Some(record) = record else {
            return ToDo::default();
        };
        let make = match record.here.is_empty() {
            true => record.profiles.first().cloned(),
            false => None,
        };
        let (on, off): (Vec<String>, Vec<String>) =
            record.here.iter().cloned().partition(|name| is_on(name));
        ToDo {
            turn_on: off.into_iter().chain(make.clone()).collect(),
            make,
            on,
        }
    }

    /// Does it.
    pub fn run(&self, call: &Call) -> Result<(), Failure> {
        if let Some(name) = &self.make {
            mesa(name, &["profile", "create", name, &vault(call, name)?])?;
        }
        for name in &self.turn_on {
            mesa(name, &["automations", "install"])?;
        }
        Ok(())
    }

    /// What is on already, in words.
    pub fn sends(&self) -> Option<String> {
        let names: Vec<&str> = self.on.iter().map(String::as_str).collect();
        (!names.is_empty()).then(|| {
            format!(
                "Mesa's scheduler sends the record of {} every hour, even with Mesa closed.",
                profiles(&names)
            )
        })
    }

    pub fn words(&self) -> Vec<String> {
        let make = self.make.as_ref().map(|name| {
            format!("Mesa makes a profile called {name}, with its own notes. For work, switch to it at the top right.")
        });
        let names: Vec<&str> = self.turn_on.iter().map(String::as_str).collect();
        let send = (!names.is_empty()).then(|| {
            format!(
                "Mesa's scheduler starts for {}: it sends the record every hour, even with Mesa closed.",
                profiles(&names)
            )
        });
        make.into_iter().chain(send).collect()
    }
}

pub(super) fn scheduler_is_on(profile: &str) -> bool {
    mesa(profile, &["automations", "status"]).is_ok_and(|said| said["data"]["installed"] == true)
}
