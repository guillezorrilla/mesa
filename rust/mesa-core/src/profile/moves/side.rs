//! One of the two profiles of a move, opened by its name: the calls of its stores, its folder and its
//! vault.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::{context, profiles};

pub(super) struct Side {
    pub name: String,
    /// The command as if it was given with this profile.
    pub call: Call,
    pub root: PathBuf,
    pub vault: PathBuf,
    /// Null for a profile that is not there yet.
    pub config: Value,
    /// Set when `vault` is one to be made for this profile.
    pub fresh: Option<Fresh>,
    /// The profile that uses this one's vault now, when that is why.
    pub shares: Option<String>,
}

/// Why a profile gets a vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Fresh {
    /// The profile is made too.
    New,
    /// The folder its config names is not there.
    Missing,
    /// Another profile uses it too, most often the one the projects come from.
    Shared,
}

impl Side {
    pub fn is_new(&self) -> bool {
        self.config.is_null()
    }

    pub fn path(&self, key: &str) -> PathBuf {
        PathBuf::from(context::path_of(&self.call, key))
    }

    /// The profile `name` as it is; none when there is none.
    fn open(call: &Call, name: &str) -> Result<Option<Side>, Failure> {
        let mut own = call.clone();
        own.values = own.values.with("profile", name);
        let root = PathBuf::from(context::path_of(&own, "root"));
        if !root.join("config.yaml").exists() {
            return Ok(None);
        }
        let config = crate::profile::config::opened(&own)?;
        let vault = PathBuf::from(config["vault"].as_str().unwrap_or_default());
        Ok(Some(Side {
            name: name.to_owned(),
            call: own,
            root,
            vault,
            config,
            fresh: None,
            shares: None,
        }))
    }

    /// The profile the command runs in as it is, though it may not be there yet.
    pub fn bare(call: &Call) -> Result<Side, Failure> {
        let name = context::current(call);
        Ok(Side::open(call, &name)?.unwrap_or_else(|| Side {
            root: PathBuf::from(context::path_of(call, "root")),
            call: call.clone(),
            vault: PathBuf::new(),
            config: Value::Null,
            fresh: Some(Fresh::New),
            shares: None,
            name,
        }))
    }

    /// The profile the command runs in.
    pub fn here(call: &Call) -> Result<Side, Failure> {
        Side::there(call, &context::current(call))
    }

    pub fn there(call: &Call, name: &str) -> Result<Side, Failure> {
        let none = || Failure::new("not_found", format!("no profile {name}"));
        Side::open(call, name)?.ok_or_else(none)
    }

    /// The profile `name` as it will be: one that is not there, that has no vault or that shares the one
    /// of `from` gets `vault`, else a suggested one. A vault that is there stays, and `vault` may only
    /// name that one, as a second run does.
    pub fn target(
        call: &Call,
        from: &Side,
        name: &str,
        vault: Option<&str>,
    ) -> Result<Side, Failure> {
        if !profiles::valid(name) {
            let message =
                format!("{name:?} is not a profile name: use 1 to 64 letters, digits, - or _");
            return Err(Failure::usage(message));
        }
        let vault = vault.map(crate::shared::state::absolute).transpose()?;
        let mut own = call.clone();
        own.values = own.values.with("profile", name);
        let mut side = Side::open(call, name)?.unwrap_or_else(|| Side {
            name: name.to_owned(),
            root: PathBuf::from(context::path_of(&own, "root")),
            call: own,
            vault: PathBuf::new(),
            config: Value::Null,
            fresh: Some(Fresh::New),
            shares: None,
        });
        if real(&from.root) == real(&side.root) {
            let message = format!("the projects are in {name} already");
            return Err(Failure::usage(message));
        }
        let vaults = profiles::vaults(call);
        let uses = |vault: &Path| {
            let from = std::iter::once((&from.name, &from.vault));
            let all = from.chain(vaults.iter().map(|(name, vault)| (name, vault)));
            let mut others = all.filter(|(other, _)| *other != name);
            others
                .find(|(_, own)| overlap(own, vault))
                .map(|(other, _)| other.clone())
        };
        if !side.is_new() {
            side.shares = uses(&side.vault);
            side.fresh = match () {
                _ if side.shares.is_some() => Some(Fresh::Shared),
                _ if !side.vault.is_dir() => Some(Fresh::Missing),
                _ => None,
            };
        }
        if side.fresh.is_none() {
            let other = vault.is_some_and(|v| real(Path::new(&v)) != real(&side.vault));
            return match other {
                true => Err(Failure::usage(format!(
                    "profile {name} has a vault already: leave out --vault"
                ))),
                false => Ok(side),
            };
        }
        side.vault = match vault {
            Some(vault) => PathBuf::from(vault),
            None => suggested(name),
        };
        match uses(&side.vault) {
            None => Ok(side),
            Some(other) => Err(Failure::usage(format!(
                "{} is the vault of the profile {other}: each profile has a vault of its own",
                side.vault.display()
            ))),
        }
    }
}

/// Where a new vault goes: the usual place, or the first one beside it that is free.
fn suggested(name: &str) -> PathBuf {
    let usual = crate::profile::init::suggested_vault(name);
    let more = (2..100).map(|n| format!("{usual}-{n}"));
    let mut all = std::iter::once(usual.clone()).chain(more);
    let free = all.find(|path| std::fs::symlink_metadata(path).is_err());
    PathBuf::from(free.unwrap_or(usual))
}

/// Whether one folder is the other or is in it, whatever their paths are called.
fn overlap(a: &Path, b: &Path) -> bool {
    let (a, b) = (real(a), real(b));
    a.starts_with(&b) || b.starts_with(&a)
}

/// `path` with its links followed as far as it is there.
fn real(path: &Path) -> PathBuf {
    if let Ok(real) = path.canonicalize() {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => real(parent).join(name),
        _ => path.to_owned(),
    }
}

/// Refuses to go on while records of `side` are still to reach its company; `then` is what to do after.
pub(super) fn all_sent(side: &Side, then: &str) -> Result<(), Failure> {
    match crate::audit::sending::status::unsent(&side.call, &side.config)? {
        0 => Ok(()),
        unsent => Err(Failure::usage(format!(
            "{unsent} records of {} are still to be sent to your company's audit log: they go within the hour (mesa audit status), then {then}",
            side.name
        ))),
    }
}

/// Refuses two profiles that share a vault: removing the original would remove the copy.
pub(super) fn apart(from: &Side, to: &Side) -> Result<(), Failure> {
    match overlap(&from.vault, &to.vault) {
        false => Ok(()),
        true => Err(Failure::usage(format!(
            "{} and {} share the vault {}: give {} a vault of its own first",
            from.name,
            to.name,
            from.vault.display(),
            to.name
        ))),
    }
}
