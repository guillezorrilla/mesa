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

    /// The profile `name`, as it will be when there is none: with `vault`, else the suggested one. One
    /// that is there keeps its vault, and `vault` may only name that one, as a second run does.
    pub fn target(call: &Call, name: &str, vault: Option<&str>) -> Result<Side, Failure> {
        if !profiles::valid(name) {
            let message =
                format!("{name:?} is not a profile name: use 1 to 64 letters, digits, - or _");
            return Err(Failure::usage(message));
        }
        if let Some(there) = Side::open(call, name)? {
            let same = |vault: &str| -> Result<bool, Failure> {
                let given = crate::shared::state::absolute(vault)?;
                Ok(real(Path::new(&given)) == real(&there.vault))
            };
            return match vault.map(same).transpose()? {
                Some(false) => Err(Failure::usage(format!(
                    "profile {name} has a vault already: leave out --vault"
                ))),
                _ => Ok(there),
            };
        }
        let vault = match vault {
            Some(vault) => crate::shared::state::absolute(vault)?,
            None => crate::profile::init::suggested_vault(name),
        };
        let mut own = call.clone();
        own.values = own.values.with("profile", name);
        Ok(Side {
            name: name.to_owned(),
            root: PathBuf::from(context::path_of(&own, "root")),
            call: own,
            vault: PathBuf::from(vault),
            config: Value::Null,
        })
    }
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

/// Refuses two profiles that are one, or that share a vault: what is copied would be there already,
/// and removing the original would remove the copy.
pub(super) fn apart(from: &Side, to: &Side) -> Result<(), Failure> {
    if real(&from.root) == real(&to.root) {
        let message = format!("the projects are in {} already", to.name);
        return Err(Failure::usage(message));
    }
    let (a, b) = (real(&from.vault), real(&to.vault));
    if a.starts_with(&b) || b.starts_with(&a) {
        return Err(Failure::usage(format!(
            "{} and {} share the vault {}: give {} a vault of its own first",
            from.name,
            to.name,
            from.vault.display(),
            to.name
        )));
    }
    Ok(())
}
