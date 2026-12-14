//! A registered project's profile-local presentation (projects/projects.ts): `mesa projects
//! update` (`updateProject`: its label, pin, hiding, place in its group and session card order)
//! and `mesa projects visit` (`visitProject`: a workspace visit counted for sidebar sorting).
//! Neither renames mesa.yaml nor keeps a receipt.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, say_data, usage_error};

/// What `projects update` sets (`ProjectUpdate`).
#[derive(Default)]
struct Patch {
    label: Option<String>,
    pinned: Option<bool>,
    hidden: Option<bool>,
    up: Option<bool>,
    session_order: Option<Vec<String>>,
}

pub fn update(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let name = call.one("name")?;
    let value = |flag: &str| call.values.value(flag);
    // The CLI reads its flags before the service runs.
    let flag = |flag: &str, yes: &str, no: &str| match value(flag) {
        None => Ok(None),
        Some(v) if v == yes => Ok(Some(true)),
        Some(v) if v == no => Ok(Some(false)),
        Some(_) => Err(format!("--{flag} must be {yes} or {no}")),
    };
    let up = match flag("move", "up", "down") {
        Ok(up) => up,
        Err(message) => return Some(usage_error(json, &message)),
    };
    let (pinned, hidden) = match (
        flag("pinned", "true", "false"),
        flag("hidden", "true", "false"),
    ) {
        (Ok(p), Ok(h)) => (p, h),
        (Err(message), _) | (_, Err(message)) => return Some(usage_error(json, &message)),
    };
    let session_order = value("session-order").map(|v| {
        v.split(',')
            .map(|s| crate::schema::js_trim(s).to_owned())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
    });
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    let given = ["label", "pinned", "hidden", "move", "session-order"]
        .iter()
        .any(|f| call.values.given(f));
    if !given {
        return Some(usage_error(
            json,
            "set a label, pin, hide, move, or session order",
        ));
    }
    let label = match crate::project_register::label(value("label")) {
        Ok(label) => label,
        Err(failure) => return Some(failure.answer(json)),
    };
    if let Some(ids) = &session_order {
        let mut seen = std::collections::HashSet::new();
        let bad = ids.len() > 500
            || ids.iter().any(|id| {
                !seen.insert(id)
                    || id.encode_utf16().count() > 100
                    || !(crate::profile::is_session_id(id) || crate::profile::is_foreign_id(id))
            });
        if bad {
            return Some(usage_error(
                json,
                "session order must be distinct session ids",
            ));
        }
    }
    let patch = Patch {
        label,
        pinned,
        hidden,
        up,
        session_order,
    };
    let registry = crate::profile::path(call, "registry")?;
    let changed = change(
        Path::new(&registry),
        name,
        |entry| {
            let mut next = entry.clone();
            if patch.session_order.is_some() {
                next.remove("sessionOrder");
            }
            if let Some(label) = &patch.label {
                next.insert("label".into(), json!(label));
            }
            if let Some(pinned) = patch.pinned {
                next.insert("pinned".into(), json!(pinned));
            }
            if let Some(hidden) = patch.hidden {
                next.insert("hidden".into(), json!(hidden));
            }
            if let Some(ids) = patch.session_order.as_ref().filter(|ids| !ids.is_empty()) {
                next.insert("sessionOrder".into(), json!(ids));
            }
            next
        },
        patch.up,
    );
    Some(match changed {
        Ok(mut updated) => {
            updated["receipt"] = Value::Null;
            say_data(json, &updated, &format!("updated project {name}"))
        }
        Err(failure) => failure.answer(json),
    })
}

pub fn visit(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let name = call.one("name")?;
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    let registry = crate::profile::path(call, "registry")?;
    let at = crate::state::now_iso();
    let visited = change(
        Path::new(&registry),
        name,
        |entry| {
            let mut next = entry.clone();
            let visits = entry.get("visits").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
            next.insert("visits".into(), crate::js_json::number(visits));
            let kept = entry
                .get("visitedAt")
                .and_then(Value::as_str)
                .filter(|old| *old > at.as_str());
            next.insert("visitedAt".into(), json!(kept.unwrap_or(&at)));
            next
        },
        None,
    );
    Some(match visited {
        Ok(entry) => say_data(json, &entry, &format!("visited project {name}")),
        Err(failure) => failure.answer(json),
    })
}

/// `updateRegistry` on the entry named `name`: `edit` of it in its place, then with `up`
/// (`Some(true)` up, `Some(false)` down) swapped with the nearest neighbour pinned as it is.
fn change(
    registry: &Path,
    name: &str,
    edit: impl FnOnce(&Map<String, Value>) -> Map<String, Value>,
    up: Option<bool>,
) -> Result<Value, Failure> {
    let missing = || {
        Failure::new(
            "not_found",
            format!("no project named {name}; see mesa projects"),
        )
    };
    // readRegistry's invalid_config comes before the lock.
    if let Some(Err(failure)) = crate::projects::registry_read(registry) {
        return Err(failure);
    }
    let changed = crate::projects::change_registry(registry, |entries| {
        let Some(index) = entries.iter().position(|e| e["name"] == name) else {
            return Some(Err(missing()));
        };
        let updated = Value::Object(edit(entries[index].as_object()?));
        entries[index] = updated.clone();
        if let Some(up) = up {
            let pinned = |e: &Value| e["pinned"] == true;
            let mut neighbor = index as isize + if up { -1 } else { 1 };
            while let Some(e) = usize::try_from(neighbor).ok().and_then(|n| entries.get(n)) {
                if pinned(e) == pinned(&updated) {
                    break;
                }
                neighbor += if up { -1 } else { 1 };
            }
            if let Some(n) = usize::try_from(neighbor)
                .ok()
                .filter(|n| *n < entries.len())
            {
                entries.swap(index, n);
            }
        }
        Some(Ok(updated))
    });
    match changed {
        Some(result) => result,
        None if crate::projects::registry(registry).is_some() => {
            Err(crate::project_register::registry_locked(registry))
        }
        None => Err(missing()),
    }
}
