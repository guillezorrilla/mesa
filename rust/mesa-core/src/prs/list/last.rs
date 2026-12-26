//! The last list of each project, in the profile's `prs/.list.json`: what Reviews shows at once, while the
//! next one is read. It is only ever shown, never acted on.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::prs::reach::projects::asked_for;
use crate::shared::state::{change_object, now_iso, read_object};

/// `{readAt, projects: {<name>: {at, listed}}}`: when every project was last read, and each one's part.
fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "prs")).join(".list.json")
}

/// Keeps project `name`'s part, as soon as it is read; one that did not read leaves the part before it.
pub(super) fn keep(call: &Call, name: &str, listed: &Value) {
    if !listed["prs"].is_array() {
        return;
    }
    change_object(&file(call), |all| {
        let projects = all.entry("projects").or_insert_with(|| json!({}));
        let part = json!({"at": now_iso(), "listed": listed});
        projects.as_object_mut()?.insert(name.to_owned(), part);
        Some(())
    });
}

/// Every one of `names` was read: any other is gone, or on no provider now.
pub(super) fn keep_only(call: &Call, names: &[&str]) {
    change_object(&file(call), |all| {
        if let Some(projects) = all.get_mut("projects").and_then(Value::as_object_mut) {
            projects.retain(|name, _| names.contains(&name.as_str()));
        }
        // With none of them ever read there is no list yet.
        let none = all.get("projects").is_none_or(|kept| kept == &json!({}));
        if names.is_empty() || !none {
            all.insert("readAt".into(), json!(now_iso()));
        }
        Some(())
    });
}

/// The kept part of each registered project, or of the one asked for, and when they were all read; null
/// when they never were.
pub(super) fn read(call: &Call, only: Option<&str>) -> Result<(Vec<Value>, Value), ExitCode> {
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&registry))
        .map_err(|failure| failure.answer(call.json))?;
    let names = asked_for(call, &registry, only)?;
    let names = names.iter().filter_map(|entry| entry["name"].as_str());
    let all = json!(read_object(&file(call)));
    let part = |name: &str| &all["projects"][name];
    let at = match only {
        Some(only) => part(only)["at"].clone(),
        None => all["readAt"].clone(),
    };
    let parts = names.map(|name| part(name)["listed"].clone());
    Ok((parts.collect(), at))
}
