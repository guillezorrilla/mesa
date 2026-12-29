//! Only definitions persist. Each save compares the revision under the same lock as the write.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Library, Pair};
use crate::cli::output::Failure;
use crate::shared::state::{Change, change_json, read_json};

pub(super) fn sensitive(key: &str) -> bool {
    let key = key.trim().to_ascii_lowercase().replace(['-', '_'], "");
    matches!(
        key.as_str(),
        "key" | "pass" | "auth" | "session" | "sessionid"
    ) || [
        "authorization",
        "cookie",
        "apikey",
        "token",
        "secret",
        "password",
        "privatekey",
        "credential",
        "signature",
        "bearer",
        "pwd",
        "jwt",
        "passphrase",
        "accesskey",
        "secretkey",
    ]
    .iter()
    .any(|part| key.contains(part))
}

pub(super) fn placeholder(value: &str) -> bool {
    let value = value.trim();
    let value = value
        .split_once(' ')
        .filter(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("Bearer") || scheme.eq_ignore_ascii_case("Basic")
        })
        .map_or(value, |(_, rest)| rest.trim());
    value
        .strip_prefix("{{")
        .and_then(|v| v.strip_suffix("}}"))
        .is_some_and(|name| !name.trim().is_empty() && !name.contains(['{', '}']))
}

fn credentials(key: &str, value: &str) -> Result<(), Failure> {
    if sensitive(key) && !value.is_empty() && !placeholder(value) {
        return Err(Failure::usage(
            "Use a {{variable}} for credentials and supply its value only when sending.",
        ));
    }
    Ok(())
}

fn pairs(rows: &[Pair]) -> Result<(), Failure> {
    rows.iter()
        .try_for_each(|row| credentials(&row.key, &row.value))
}

fn validate(library: &Library) -> Result<(), Failure> {
    let mut ids = HashSet::new();
    let mut check = |id: &str, name: &str| {
        if id.trim().is_empty() || !ids.insert(id.to_owned()) {
            return Err(Failure::usage("Each API item needs a unique, nonempty ID."));
        }
        if name.trim().is_empty() {
            return Err(Failure::usage("Give each API item a name."));
        }
        Ok(())
    };
    for workspace in &library.workspaces {
        check(&workspace.id, &workspace.name)?;
        for environment in &workspace.environments {
            check(&environment.id, &environment.name)?;
            pairs(&environment.variables)?;
        }
        for collection in &workspace.collections {
            check(&collection.id, &collection.name)?;
            pairs(&collection.variables)?;
            for request in &collection.requests {
                check(&request.id, &request.name)?;
                request.validate().map_err(Failure::usage)?;
                pairs(&request.headers)?;
                if let Some((_, query)) = request.url.split_once('?') {
                    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
                        credentials(&key, &value)?;
                    }
                }
                if url::Url::parse(&request.url)
                    .is_ok_and(|url| !url.username().is_empty() || url.password().is_some())
                {
                    return Err(Failure::usage("Remove credentials from the request URL."));
                }
            }
        }
    }
    Ok(())
}

fn decode(value: Option<&Value>) -> Result<Library, Failure> {
    let Some(value) = value else {
        return Ok(Library::default());
    };
    let library = Library::deserialize(value)
        .map_err(|_| Failure::new("invalid_config", "Cannot read the API Studio library."))?;
    validate(&library)?;
    Ok(library)
}

pub(super) fn list(path: &Path) -> Result<Library, Failure> {
    let value = read_json(path)
        .ok_or_else(|| Failure::new("invalid_config", "Cannot read the API Studio library."))?;
    decode(value.as_ref())
}

pub(super) fn save(path: &Path, mut library: Library) -> Result<Library, Failure> {
    validate(&library)?;
    change_json(path, |current| {
        let old = match decode(current) {
            Ok(old) => old,
            Err(error) => return Change::Fail(error),
        };
        if old.revision != library.revision {
            return Change::Fail(Failure::new(
                "conflict",
                "The API library changed. Reload before saving.",
            ));
        }
        if library.revision >= (1 << 53) - 1 {
            return Change::Fail(Failure::internal("API library revision limit reached."));
        }
        library.revision += 1;
        Change::Next(json!(library), library)
    })
    .ok_or_else(|| Failure::internal("Cannot update the API library. Check the file and retry."))?
}
