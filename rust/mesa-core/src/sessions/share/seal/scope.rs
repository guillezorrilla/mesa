//! The selected conversation and its current Crew, checked together before choosing a store.

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::js_json::str_of;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub(in crate::sessions::share) struct Scope {
    pub root: Value,
    pub crew: Vec<(Value, usize)>,
    pub pinned: Option<String>,
    pub expected: String,
}

impl Scope {
    fn records(&self) -> impl Iterator<Item = &Value> {
        std::iter::once(&self.root).chain(self.crew.iter().map(|(r, _)| r))
    }

    pub(super) fn check_privacy(&self, call: &Call) -> Result<(), Failure> {
        let sessions = crate::profile::context::path_of(call, "sessions");
        let dir = Path::new(&sessions);
        for record in self.records() {
            if crate::sessions::record::privacy::private(
                dir,
                record.as_object().expect("a session"),
            ) || crate::sessions::record::privacy::protected(dir, str_of(record, "id"))
            {
                return Err(Failure::usage(format!(
                    "session {} received private task decisions and cannot be shared",
                    str_of(record, "id")
                )));
            }
        }
        Ok(())
    }
}

pub(in crate::sessions::share) fn scope(call: &Call, id: &str) -> Result<Scope, Failure> {
    enabled(call)?;
    let sessions = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&sessions);
    let mut ordered = crate::sessions::end::descendants::order(dir, id).ok_or_else(|| {
        Failure::usage("cannot check the crew: a session record could not be read")
    })?;
    let Some((root, _)) = ordered.pop() else {
        crate::sessions::record::store::record(dir, id)?;
        return Err(Failure::usage("the session changed, try sharing again"));
    };
    // Local ids stay on this Mac. The link uses positions, with the selected session at zero.
    let mut positions = HashMap::from([(id.to_owned(), 0)]);
    let mut crew = Vec::new();
    for (child, parent) in ordered.into_iter().rev() {
        let Some(&parent) = parent.as_ref().and_then(|p| positions.get(p)) else {
            continue;
        };
        if child["kind"] != "interactive" {
            continue;
        }
        positions.insert(str_of(&child, "id").to_owned(), crew.len() + 1);
        crew.push((child, parent));
    }
    let expected = crew
        .iter()
        .map(|(r, _)| str_of(r, "id"))
        .collect::<Vec<_>>()
        .join(",");
    if let Some(given) = call.values.value("expect")
        && given != expected
    {
        return Err(Failure::usage("the crew changed, review the share again")
            .with(json!({"reason":"crew_changed"})));
    }
    let mut scope = Scope {
        root,
        crew,
        pinned: None,
        expected,
    };
    scope.check_privacy(call)?;
    let mut names = HashSet::new();
    for record in scope.records() {
        let additional = record.get("additional").and_then(Value::as_array);
        let additional = additional.into_iter().flatten().map(|a| &a["project"]);
        for name in record.get("project").into_iter().chain(additional) {
            if let Some(name) = name.as_str() {
                names.insert(name);
            }
        }
    }
    scope.pinned = pinned(call, names, false)?;
    Ok(scope)
}

pub(in crate::sessions::share) fn pinned<'a>(
    call: &Call,
    names: impl IntoIterator<Item = &'a str>,
    require_known: bool,
) -> Result<Option<String>, Failure> {
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&registry))?;
    let mut pinned = None;
    for name in names {
        let Some(entry) = registry.iter().find(|e| e["name"] == name) else {
            if require_known {
                return Err(Failure::usage(
                    "Cannot verify the linked project's sharing policy.",
                ));
            }
            continue;
        };
        let root = Path::new(entry["path"].as_str().unwrap_or_default());
        let file = root.join("mesa.yaml");
        if require_known {
            let unavailable =
                || Failure::usage("Cannot verify the linked project's sharing policy.");
            if !root.is_dir() {
                return Err(unavailable());
            }
            match file.symlink_metadata() {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Ok(_) if file.is_file() => {}
                _ => return Err(unavailable()),
            }
        } else if !file.exists() {
            continue;
        }
        // One that does not read may say no.
        let sharing = &crate::projects::registry::load(&file, true)?["sharing"];
        if sharing["store"] == "own" {
            pinned = Some(name.to_owned());
        }
        if *sharing == false {
            let message = format!(
                "project {name} keeps its sessions unshared: its mesa.yaml says sharing: false"
            );
            return Err(Failure::usage(message));
        }
    }
    Ok(pinned)
}

pub(in crate::sessions::share) fn enabled(call: &Call) -> Result<(), Failure> {
    crate::profile::managed::rules::on("sharing.enabled")?;
    let config = crate::profile::config::opened(call)?;
    if config["sharing"]["enabled"] == false {
        let message =
            "sharing is off in this profile: mesa config set sharing.enabled true turns it on";
        return Err(Failure::usage(message));
    }
    Ok(())
}
