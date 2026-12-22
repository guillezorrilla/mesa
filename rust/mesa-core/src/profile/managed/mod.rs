//! The Managed config (CONTEXT.md, ADR-0043): the company's settings for Mesa on this Mac, which its
//! device management delivers as one property list that only root writes. Its values stand above
//! the project's and the profile's, in every profile. It is read again at each question, so a
//! process that lives long is never behind it, and a file that cannot be trusted is an error that
//! every caller has to answer: `managed_invalid`, never "nothing set".

pub mod agents;
mod file;
pub mod gate;
mod keys;
pub mod overrides;
pub mod receipt;
pub mod rules;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;

pub use file::{Source, user_channel};
pub(crate) use keys::WEB;

/// A Managed config that holds: what it sets over the profile, and the keys only it has. It has no
/// `Debug`, as it holds secrets.
pub struct Managed {
    /// By dotted key, as `config.yaml` names it, the value as the config's schema reads it.
    profile: Vec<(String, Value)>,
    /// The keys only the managed file has, in the file's own shape; never laid over a profile.
    only: Value,
    /// Every key the file sets, dotted.
    names: Vec<String>,
}

/// The Managed config of this Mac, none when device management delivered none; `managed_invalid`
/// for one Mesa cannot trust or does not understand.
pub fn current() -> Result<Option<Managed>, Failure> {
    read(&Source::here())
}

/// `current`, from `source`.
pub fn read(source: &Source) -> Result<Option<Managed>, Failure> {
    let read = file::read(source).and_then(|tree| tree.map(keys::sorted).transpose());
    read.map_err(|why| {
        Failure::new(
            "managed_invalid",
            format!("the managed config cannot be used: {why}"),
        )
    })
}

/// `current` for a reader of settings: while the file is broken, none for the few commands that
/// still answer (managed/gate.rs), and an error for everything else.
fn for_reader() -> Result<Option<Managed>, Failure> {
    match current() {
        Err(_) if gate::answers_anyway() => Ok(None),
        read => read,
    }
}

/// `config`, a profile's own, with the managed values over it.
pub fn laid(config: Value) -> Result<Value, Failure> {
    Ok(match for_reader()? {
        Some(managed) => managed.over(config),
        None => config,
    })
}

/// The answer to setting `dotted`, which the company manages.
fn held(dotted: &str) -> Failure {
    let message = format!("{dotted} is managed by your company and cannot be changed here");
    receipt::note(dotted, &message);
    Failure::usage(message)
}

/// What setting the profile's `dotted` to `value` may write, none to remove it. It is refused when the
/// company manages it, or a part of it that `value` would change, and always while the managed config
/// cannot be used. A section set whole with the company's values in it, as it is shown, keeps the
/// person's own from `before` in their place.
pub fn may_set(
    dotted: &str,
    mut value: Option<Value>,
    before: &Value,
) -> Result<Option<Value>, Failure> {
    let Some(managed) = current()? else {
        return Ok(value);
    };
    for (key, theirs) in &managed.profile {
        if keys::within(dotted, key) {
            return Err(held(dotted));
        }
        if !keys::within(key, dotted) {
            continue;
        }
        let inside = &key[dotted.len() + 1..];
        let given = value.as_mut().and_then(|v| parent(v, inside));
        let Some((section, last)) = given.filter(|(s, last)| s.get(*last) == Some(theirs)) else {
            return Err(held(dotted));
        };
        let own = key.split('.').fold(before, |node, key| &node[key]);
        match own.is_null() {
            true => section.shift_remove(last),
            false => section.insert(last.to_owned(), own.clone()),
        };
    }
    Ok(value)
}

/// The map that holds `dotted` of `tree`, and its name there.
fn parent<'a, 'k>(
    tree: &'a mut Value,
    dotted: &'k str,
) -> Option<(&'a mut Map<String, Value>, &'k str)> {
    let mut keys = dotted.split('.');
    let last = keys.next_back()?;
    let section = keys.try_fold(tree, |node, key| node.get_mut(key))?;
    Some((section.as_object_mut()?, last))
}

/// What `mesa config --json` says of the Managed config beside the values it laid: `managed`, the
/// keys it sets, and `managedOnly`, the ones no profile has, a secret said only to be there.
/// Nothing without one.
pub fn shown(config: &mut Value) -> Result<(), Failure> {
    let Some(managed) = for_reader()? else {
        return Ok(());
    };
    config["managed"] = json!(managed.names);
    config["managedOnly"] = managed.seen();
    Ok(())
}

impl Managed {
    /// The keys only the managed file has as they may be shown: of a secret only that it is there.
    fn seen(&self) -> Value {
        let mut only = self.only.clone();
        if let Some(keys) = only.pointer_mut("/sharing/companyKeys") {
            *keys = json!(keys.as_array().map_or(0, Vec::len));
        }
        if let Some(secret) = only.pointer_mut("/signIn/clientSecret") {
            *secret = json!(true);
        }
        only
    }

    /// Whether the file sets `dotted`, or a part of it.
    pub fn sets(&self, dotted: &str) -> bool {
        self.names.iter().any(|name| keys::within(name, dotted))
    }

    /// Every key the file sets, dotted, and its value, a secret too.
    pub(crate) fn each(&self) -> impl Iterator<Item = (&str, &Value)> {
        let names = self.names.iter().map(String::as_str);
        names.map(|key| (key, self.profile(key).unwrap_or(self.only(key))))
    }

    /// How many keys the file sets.
    pub fn count(&self) -> usize {
        self.names.len()
    }

    /// The managed value of the profile's `dotted`.
    pub fn profile(&self, dotted: &str) -> Option<&Value> {
        let mut found = self.profile.iter();
        found.find(|(key, _)| key == dotted).map(|(_, value)| value)
    }

    /// The value of `dotted`, a key only the managed file has; null when it does not set it.
    pub fn only(&self, dotted: &str) -> &Value {
        dotted.split('.').fold(&self.only, |node, key| &node[key])
    }

    fn over(&self, mut config: Value) -> Value {
        for (key, value) in &self.profile {
            put(&mut config, key, value.clone());
        }
        // Codex's bypass leaves out its policy and its sandbox, so one the company sets turns it off.
        let sets = |key: &str| self.profile(key).is_some();
        if !sets("agents.codex.bypass")
            && (sets("agents.codex.sandbox") || sets("agents.codex.approvalPolicy"))
        {
            put(&mut config, "agents.codex.bypass", json!(false));
        }
        // Codex without a sandbox is its bypass by another name, whatever it asks about.
        if config["agents"]["codex"]["sandbox"] == "danger-full-access"
            && self
                .profile("agents.codex.bypass")
                .is_some_and(|b| b == false)
        {
            put(
                &mut config,
                "agents.codex.sandbox",
                json!("workspace-write"),
            );
        }
        config
    }
}

/// `value` at `dotted` in `tree`, the maps on the way made.
fn put(tree: &mut Value, dotted: &str, value: Value) {
    let mut node = tree;
    for key in dotted.split('.') {
        if !node.is_object() {
            *node = Value::Object(Map::new());
        }
        node = &mut node[key];
    }
    *node = value;
}

#[cfg(test)]
mod tests;
