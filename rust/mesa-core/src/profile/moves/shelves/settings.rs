//! The sections of a profile's config that are not as a new profile has them.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::files::changed;
use super::lists::{Entry, List, print};
use crate::cli::output::Failure;
use crate::profile::config;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::side::Side;

/// What a new profile has in each section.
fn new() -> Result<Value, Failure> {
    config::checked(&json!({"vault": "/"}))
        .map_err(|_| Failure::internal("a new config does not read"))
}

pub(super) fn all(side: &Side) -> Result<BTreeMap<String, Value>, Failure> {
    let (own, new) = (config::own(&side.path("config"))?, new()?);
    let own = own.as_ref().and_then(Value::as_object);
    let changed = own.into_iter().flatten().filter(|(k, v)| new[*k] != **v);
    Ok(changed.map(|(k, v)| (k.clone(), v.clone())).collect())
}

pub(super) fn put(side: &Side, entries: Vec<Entry>) -> Result<(), Failure> {
    let there = all(side)?;
    for (section, value, over) in entries {
        let own = there.get(&section).map(|own| print(List::Settings, own));
        if own.is_some() && own != over {
            return Err(changed(&Shelf::List(List::Settings, section)));
        }
        crate::profile::config_set::put(&side.call, &section, Some(value))?;
    }
    Ok(())
}

/// Each section as a new profile has it.
pub(super) fn take(side: &Side, gone: &[(String, String)]) -> Result<(), Failure> {
    let there = all(side)?;
    for (section, was) in gone {
        if there
            .get(section)
            .map(|own| print(List::Settings, own))
            .as_ref()
            == Some(was)
        {
            crate::profile::config_set::put(&side.call, section, None)?;
        }
    }
    Ok(())
}
