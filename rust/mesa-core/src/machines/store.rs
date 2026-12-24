//! The machines this Mac knows, in `~/.mesa/.machines.json`: a name, the way there and the profile
//! there. The way is a name in the person's SSH config, or an address Mesa keeps itself (own/, ADR-0055).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::cloud::made::Made;
use super::own::address::{Address, PORT};
use crate::cli::output::Failure;
use crate::shared::state::Change;

/// How `ssh` finds a machine.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    /// A name in the person's SSH config, which has the address and the key.
    Alias(String),
    /// An address Mesa keeps, with a key of its own.
    Own(Address),
}

impl Way {
    /// Where git goes, before the `:` of a path.
    pub fn for_git(&self) -> String {
        match self {
            Way::Alias(alias) => alias.clone(),
            Way::Own(address) => format!("{}@{}", address.user, address.bracketed()),
        }
    }

    /// What a person gives their own `ssh` to go there.
    pub fn by_hand(&self) -> String {
        match self {
            Way::Alias(alias) => alias.clone(),
            Way::Own(address) if address.port == PORT => address.target(),
            Way::Own(address) => format!("-p {} {}", address.port, address.target()),
        }
    }
}

impl std::fmt::Display for Way {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Way::Alias(alias) => f.write_str(alias),
            Way::Own(address) => address.fmt(f),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub name: String,
    pub way: Way,
    pub profile: String,
    /// The setup steps the person leaves out, by id (setup/steps.rs).
    pub skipped: Vec<String>,
    /// What Mesa made for it at a cloud, when it did (ADR-0058).
    pub made: Option<Made>,
}

impl Machine {
    /// The options of `ssh` that lead to one that Mesa made at a cloud.
    pub fn cloud_way(&self) -> Vec<String> {
        let made = self.made.as_ref();
        made.map_or(Vec::new(), |made| made.cloud().way(&self.name, made))
    }

    /// What a person puts before a quoted command to run it there in their own terminal. For an address of
    /// Mesa's own only `mesa` has the key.
    pub fn terminal_by_hand(&self) -> String {
        match &self.way {
            Way::Alias(alias) => format!("ssh -t {alias}"),
            Way::Own(_) => format!("mesa machines terminal {} -- sh -c", self.name),
        }
    }
}

/// 1 to 64 letters, digits, `.`, `_` or `-`, not starting with `-`: so an alias is never an option
/// of `ssh`, nor anything a shell reads.
pub fn valid(word: &str) -> bool {
    (1..=64).contains(&word.len())
        && !word.starts_with('-')
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

impl Machine {
    /// Checked on the way in and again on the way out, as the file can be edited by hand.
    pub fn checked(name: &str, way: Way, profile: &str) -> Result<Machine, Failure> {
        let alias = match &way {
            Way::Alias(alias) => Some((alias.as_str(), "an SSH alias")),
            Way::Own(_) => None,
        };
        for (word, what) in [(name, "a machine's name")].into_iter().chain(alias) {
            if !valid(word) {
                let quoted = serde_json::to_string(word).unwrap_or_default();
                return Err(Failure::usage(format!(
                    "{quoted} is not {what}: use letters, digits, ., _ and -, and do not start with -"
                )));
            }
        }
        if !crate::profile::profiles::valid(profile) || profile.starts_with('-') {
            let quoted = serde_json::to_string(profile).unwrap_or_default();
            return Err(Failure::usage(format!(
                "{quoted} is not a profile name: use 1 to 64 letters, digits, - or _"
            )));
        }
        Ok(Machine {
            name: name.to_owned(),
            way,
            profile: profile.to_owned(),
            skipped: Vec::new(),
            made: None,
        })
    }

    fn read(value: &Value) -> Result<Machine, Failure> {
        let text = |key: &str| value[key].as_str().unwrap_or_default();
        let way = match value.get("address").and_then(Value::as_str) {
            None => Way::Alias(text("alias").to_owned()),
            Some(address) => Address::read(address)
                .map(Way::Own)
                .ok_or_else(|| unreadable("an address is not one"))?,
        };
        let mut machine = Machine::checked(text("name"), way, text("profile"))
            .map_err(|f| unreadable(&f.message))?;
        let skipped = value["skipped"].as_array().into_iter().flatten();
        machine.skipped = skipped
            .filter_map(|s| Some(s.as_str()?.to_owned()))
            .collect();
        // An entry of before the other clouds has Google's name.
        if let Some(cloud) = value.get("cloud").or(value.get("google")) {
            let made =
                Made::read(cloud).ok_or_else(|| unreadable("a machine at a cloud is not one"))?;
            machine.made = Some(made);
        }
        Ok(machine)
    }

    pub fn json(&self) -> Value {
        let mut data = json!({"name": self.name, "profile": self.profile});
        match &self.way {
            Way::Alias(alias) => data["alias"] = json!(alias),
            Way::Own(address) => data["address"] = json!(address.to_string()),
        }
        if !self.skipped.is_empty() {
            data["skipped"] = json!(self.skipped);
        }
        if let Some(made) = &self.made {
            data["cloud"] = made.json();
        }
        data
    }
}

fn file() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/.machines.json")
}

fn unreadable(why: &str) -> Failure {
    Failure::new(
        "invalid_config",
        format!("{} does not read: {why}", file().display()),
    )
}

fn listed(value: Option<&Value>) -> Result<Vec<Machine>, Failure> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Array(all)) => all.iter().map(Machine::read).collect(),
        Some(_) => Err(unreadable("not a list")),
    }
}

pub fn list() -> Result<Vec<Machine>, Failure> {
    let read = crate::shared::state::read_json(&file()).ok_or_else(|| unreadable("not JSON"))?;
    listed(read.as_ref())
}

pub fn find(name: &str) -> Result<Machine, Failure> {
    let known = list()?;
    known
        .into_iter()
        .find(|m| m.name == name)
        .ok_or_else(|| missing(name))
}

fn missing(name: &str) -> Failure {
    let quoted = serde_json::to_string(name).unwrap_or_default();
    Failure::new(
        "not_found",
        format!("no machine {quoted}: see mesa machines list"),
    )
}

fn change<R>(edit: impl FnOnce(&mut Vec<Machine>) -> Result<R, Failure>) -> Result<R, Failure> {
    crate::shared::state::change_json(&file(), |current| {
        let mut all = match listed(current) {
            Ok(all) => all,
            Err(failure) => return Change::Fail(failure),
        };
        match edit(&mut all) {
            Ok(done) => Change::Next(all.iter().map(Machine::json).collect(), done),
            Err(failure) => Change::Fail(failure),
        }
    })
    .unwrap_or_else(|| Err(unreadable("it cannot be read or written")))
}

pub fn add(machine: &Machine) -> Result<(), Failure> {
    change(|all| {
        if all
            .iter()
            .any(|m| m.name.eq_ignore_ascii_case(&machine.name))
        {
            return Err(Failure::usage(format!(
                "there is a machine {} already",
                machine.name
            )));
        }
        // Its key is made for one machine alone.
        if let Way::Own(address) = &machine.way
            && let Some(same) = all.iter().find(|m| m.way == machine.way)
        {
            return Err(Failure::usage(format!(
                "{address} is {} already",
                same.name
            )));
        }
        all.push(machine.clone());
        Ok(())
    })
}

/// Leaves the setup step `step` out, or takes it in again.
pub fn skip(name: &str, step: &str, out: bool) -> Result<Machine, Failure> {
    change(|all| {
        let machine = all.iter_mut().find(|m| m.name == name);
        let machine = machine.ok_or_else(|| missing(name))?;
        machine.skipped.retain(|s| s != step);
        if out {
            machine.skipped.push(step.to_owned());
        }
        Ok(machine.clone())
    })
}

/// Keeps what is made at a cloud for the machine `name`.
pub fn keep_made(name: &str, made: &Made) -> Result<Machine, Failure> {
    change(|all| {
        let machine = all.iter_mut().find(|m| m.name == name);
        let machine = machine.ok_or_else(|| missing(name))?;
        machine.made = Some(made.clone());
        Ok(machine.clone())
    })
}

pub fn remove(name: &str) -> Result<Machine, Failure> {
    change(|all| {
        let at = all.iter().position(|m| m.name == name);
        at.map(|at| all.remove(at)).ok_or_else(|| missing(name))
    })
}

#[cfg(test)]
mod tests {
    use super::valid;

    #[test]
    fn an_alias_is_no_option_and_nothing_a_shell_reads() {
        for good in ["tide-pool", "a", "north.pier_2"] {
            assert!(valid(good), "{good}");
        }
        for bad in [
            "",
            "-oProxyCommand=x",
            "a b",
            "a;b",
            "$(id)",
            "me@host",
            "a/b",
            "caf\u{e9}",
            "a\nb",
        ] {
            assert!(!valid(bad), "{bad}");
        }
        assert!(!valid(&"a".repeat(65)));
    }
}
