//! What was said in a group and whose turn it is: one file for each group, changed under its lock.
//! Messages are only added to it.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::round;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::state::Change;

fn file(call: &Call, group: &Value) -> PathBuf {
    let root = crate::profile::context::path_of(call, "root");
    let id = group["id"].as_str().unwrap_or_default();
    Path::new(&root)
        .join("bot-groups")
        .join(format!("{id}.json"))
}

fn unread(group: &Value) -> Failure {
    Failure::internal(format!("what was said in {} does not read", group["name"]))
}

pub(crate) fn read(call: &Call, group: &Value) -> Result<Value, Failure> {
    let read = crate::shared::state::read_json(&file(call, group)).ok_or_else(|| unread(group))?;
    Ok(read.unwrap_or_else(round::empty))
}

/// `f` on the state of `group`, kept.
/// shortcut: the whole log is written at each change; split it by month when one grows past some MB.
pub(crate) fn change<T>(
    call: &Call,
    group: &Value,
    f: impl FnOnce(&mut Value) -> T,
) -> Result<T, Failure> {
    crate::shared::state::change_json::<T, ()>(&file(call, group), |now| {
        let mut state = now.cloned().unwrap_or_else(round::empty);
        let out = f(&mut state);
        Change::Next(state, out)
    })
    .and_then(Result::ok)
    .ok_or_else(|| unread(group))
}

pub(crate) fn remove(call: &Call, group: &Value) -> Result<(), Failure> {
    crate::shared::state::remove(&file(call, group)).ok_or_else(|| unread(group))
}
