//! The machines this Mac knows, in `~/.mesa/.machines.json`: a name, an SSH alias and the profile
//! there. No address and no key: those stay in the person's SSH config.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::shared::state::Change;

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub name: String,
    pub alias: String,
    pub profile: String,
    /// The setup steps the person leaves out, by id (setup.rs).
    pub skipped: Vec<String>,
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
    pub fn checked(name: &str, alias: &str, profile: &str) -> Result<Machine, Failure> {
        for (word, what) in [(name, "a machine's name"), (alias, "an SSH alias")] {
            if !valid(word) {
                let quoted = serde_json::to_string(word).unwrap_or_default();
                return Err(Failure::new(
                    "usage",
                    format!(
                        "{quoted} is not {what}: use letters, digits, ., _ and -, and do not start with -"
                    ),
                ));
            }
        }
        if !crate::profile::profiles::valid(profile) || profile.starts_with('-') {
            let quoted = serde_json::to_string(profile).unwrap_or_default();
            return Err(Failure::new(
                "usage",
                format!("{quoted} is not a profile name: use 1 to 64 letters, digits, - or _"),
            ));
        }
        Ok(Machine {
            name: name.to_owned(),
            alias: alias.to_owned(),
            profile: profile.to_owned(),
            skipped: Vec::new(),
        })
    }

    fn read(value: &Value) -> Result<Machine, Failure> {
        let text = |key: &str| value[key].as_str().unwrap_or_default();
        let mut machine = Machine::checked(text("name"), text("alias"), text("profile"))
            .map_err(|f| unreadable(&f.message))?;
        let skipped = value["skipped"].as_array().into_iter().flatten();
        machine.skipped = skipped
            .filter_map(|s| Some(s.as_str()?.to_owned()))
            .collect();
        Ok(machine)
    }

    pub fn json(&self) -> Value {
        let mut data = json!({"name": self.name, "alias": self.alias, "profile": self.profile});
        if !self.skipped.is_empty() {
            data["skipped"] = json!(self.skipped);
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
            return Err(Failure::new(
                "usage",
                format!("there is a machine {} already", machine.name),
            ));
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
