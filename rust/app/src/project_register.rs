//! `mesa register` (projects/projects.ts `registerProject`): the project in a folder added to the
//! profile's registry, a minimal mesa.yaml named after the folder written first with `--create`
//! when it has none, once the registration is known not to clash. No receipt: the action keeps
//! none.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, fail, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let label = match label(call.values.value("label")) {
        Ok(label) => label,
        Err(failure) => return Some(failure.answer(json)),
    };
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    let dir = crate::opened::absolute(call.one("path")?)?;
    if !Path::new(&dir).exists() {
        return Some(fail(json, "not_found", &format!("{dir} does not exist")));
    }
    let Some(real) = std::fs::canonicalize(&dir)
        .ok()
        .and_then(|p| p.to_str().map(str::to_owned))
    else {
        return Some(fail(json, "not_found", &format!("{dir} does not exist")));
    };
    let registry = crate::profile::path(call, "registry")?;
    let create = call.values.given("create");
    let (project, created) =
        match register_at(Path::new(&registry), &real, create, label.as_deref())? {
            Ok(done) => done,
            Err(failure) => return Some(failure.answer(json)),
        };
    let mut data = project.clone();
    data["path"] = json!(real);
    data["created"] = json!(created);
    if let Some(label) = &label {
        data["label"] = json!(label);
    }
    data["receipt"] = Value::Null;
    let note = if created { " (wrote mesa.yaml)" } else { "" };
    let text = format!("registered {} at {real}{note}", project["name"].as_str()?);
    Some(say_data(json, &data, &text))
}

/// `validatedLabel`: trimmed, 1 to 80 characters on one line.
pub(crate) fn label(value: Option<&str>) -> Result<Option<String>, Failure> {
    let Some(value) = value else {
        return Ok(None);
    };
    let label = crate::schema::js_trim(value);
    let units = label.encode_utf16().count();
    if units == 0 || units > 80 || label.chars().any(|c| (c as u32) < 32 || c as u32 == 127) {
        return Err(Failure::new(
            "usage",
            "project label must be 1-80 characters on one line",
        ));
    }
    Ok(Some(label.to_owned()))
}

/// `registerProject` past its checks, of the folder at `real` (its real path): the project and
/// whether its mesa.yaml was written, or core's refusal. A clash leaves the folder as it was.
pub(crate) fn register_at(
    registry: &Path,
    real: &str,
    create: bool,
    label: Option<&str>,
) -> Option<Result<(Value, bool), Failure>> {
    let created = create && !Path::new(real).join("mesa.yaml").exists();
    let project = if created {
        let name = crate::slug::slugify(Path::new(real).file_name()?.to_str()?);
        match minimal(real, &name) {
            Ok(project) => project,
            Err(failure) => return Some(Err(failure)),
        }
    } else {
        match crate::projects::project_full(real)? {
            Ok(project) => project,
            Err(failure) => return Some(Err(failure)),
        }
    };
    let name = project["name"].as_str()?.to_owned();
    let changed = crate::projects::change_registry(registry, |entries| {
        if let Some(clash) = entries
            .iter()
            .find(|e| e["name"] == name.as_str() || e["path"] == real)
        {
            let (n, p) = (clash["name"].as_str()?, clash["path"].as_str()?);
            let message = format!("already registered: {n} at {p}; run mesa unregister {n} first");
            return Some(Err(Failure::new("invalid_config", message)));
        }
        if created {
            crate::projects::restore(real, &name)?;
        }
        let mut entry = json!({"name": name, "path": real});
        if let Some(label) = label {
            entry["label"] = json!(label);
        }
        entries.push(entry);
        Some(Ok(()))
    });
    Some(match changed {
        Some(Ok(())) => Ok((project, created)),
        Some(Err(failure)) => Err(failure),
        None => Err(registry_locked(registry)),
    })
}

/// `minimalProject`: the name checked as ProjectSchema checks it, with the schema's defaults.
fn minimal(real: &str, name: &str) -> Result<Value, Failure> {
    let slug = !name.is_empty()
        && name.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        });
    let issue = if name.len() > 252 {
        "must fit projects/<name>.md: at most 252 ASCII characters"
    } else if !slug {
        "must be a slug: lowercase letters, digits, and hyphens"
    } else {
        return Ok(json!({"name": name, "priority": 0.5, "guardrail": "normal"}));
    };
    let file = format!("{real}/mesa.yaml");
    Err(
        Failure::new("invalid_config", format!("{file}: name: {issue}"))
            .with(json!({"issues": [{"path": "name", "message": issue}]})),
    )
}

/// `withFileLock`'s refusal of `registry.yaml` held by another mesa through its wait.
pub(crate) fn registry_locked(registry: &Path) -> Failure {
    let lock = format!("{}.lock", registry.display());
    crate::state::locked_by("registry.yaml", Path::new(&lock), "registry.yaml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_names_as_core_checks_them() {
        assert_eq!(label(Some("  Cove ")).unwrap().as_deref(), Some("Cove"));
        assert!(label(Some(" ")).is_err() && label(Some("a\nb")).is_err());
        assert!(minimal("/x", "lantern-cove").is_ok());
        assert!(minimal("/x", "").is_err() && minimal("/x", "a--b").is_err());
    }
}
