//! Only definitions persist. Each save compares the revision under the same lock as the write.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use super::kept::{sealed::Store, secrets};
use super::{EncodedPair, Library, Pair, Preset, Request, Workspace};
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

fn placeholder_name(value: &str) -> Option<&str> {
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
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.contains(['{', '}']))
}

pub(super) fn placeholder(value: &str) -> bool {
    placeholder_name(value).is_some()
}

pub(super) const API_KEY_NOTE: &str = "API key authorization";

pub(super) fn credential_header(key: &str, description: &str) -> bool {
    sensitive(key) || description == API_KEY_NOTE
}

pub(super) fn authorization_header(key: &str, description: &str) -> bool {
    key.eq_ignore_ascii_case("authorization")
        || key.eq_ignore_ascii_case("x-api-key")
        || description == API_KEY_NOTE
}

pub(super) fn authorization_name(row: &Pair) -> Result<&str, &'static str> {
    if row.enabled
        && super::model::token(&row.key)
        && credential_header(&row.key, &row.description)
        && let Some(name) = placeholder_name(&row.value)
    {
        return Ok(name);
    }
    Err("Use a single authorization header with a variable placeholder.")
}

pub(super) fn credential_names(requests: &[Request]) -> HashSet<&str> {
    requests
        .iter()
        .flat_map(|r| &r.headers)
        .filter(|row| credential_header(&row.key, &row.description))
        .filter_map(|row| placeholder_name(&row.value))
        .collect()
}

fn credentials(private: bool, value: &str) -> Result<(), Failure> {
    if private && !value.is_empty() && !placeholder(value) {
        return Err(Failure::usage(
            "Use a {{variable}} for credentials and supply its value only when sending.",
        ));
    }
    Ok(())
}

pub(super) fn query_credentials(query: &str, names: &mut HashSet<String>) -> Result<(), Failure> {
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if sensitive(&key) {
            credentials(true, &value)?;
            if let Some(name) = placeholder_name(&value) {
                names.insert(name.to_owned());
            }
        }
    }
    Ok(())
}

fn encoded_rows(rows: &[EncodedPair], names: &mut HashSet<String>) -> Result<(), Failure> {
    for row in rows {
        if row.part.contains(['&', '#', '\r', '\n']) {
            return Err(Failure::usage(
                "Encode separators in query and form fields.",
            ));
        }
        query_credentials(&row.part, names)?;
    }
    Ok(())
}

fn header_credentials(rows: &[Pair]) -> Result<(), Failure> {
    for row in rows {
        credentials(credential_header(&row.key, &row.description), &row.value)?;
    }
    Ok(())
}

/// Whether a variable holds a credential: by its own name, or because a request sends it as one.
fn private(row: &Pair, names: &HashSet<String>) -> bool {
    sensitive(&row.key) || names.contains(row.key.trim())
}

/// The variables that hold a credential, by the ID of their collection or environment.
pub(super) fn private_variables(
    workspaces: &[Workspace],
) -> Result<HashSet<(String, String)>, Failure> {
    let mut found = HashSet::new();
    visit(workspaces, &mut |owner, rows, names| {
        let rows = rows.iter().filter(|row| private(row, names));
        found.extend(rows.map(|row| (owner.to_owned(), row.key.trim().to_owned())));
        Ok(())
    })?;
    Ok(found)
}

fn validate_view(workspace: &Workspace) -> Result<(), Failure> {
    let Some(view) = &workspace.view else {
        return Ok(());
    };
    let environment = |id: &str| workspace.environments.iter().any(|e| e.id == id);
    if let Some(id) = &view.active_env
        && !id.is_empty()
        && !environment(id)
    {
        return Err(Failure::usage("Choose an environment in this workspace."));
    }
    let requests: HashSet<_> = workspace
        .collections
        .iter()
        .flat_map(|c| c.requests.iter().map(|r| r.id.as_str()))
        .collect();
    if let Some(id) = &view.current
        && !id.is_empty()
        && !requests.contains(id.as_str())
        && !environment(id)
        && !workspace.collections.iter().any(|c| c.id == *id)
    {
        return Err(Failure::usage("Select an item in this workspace."));
    }
    let mut seen = HashSet::new();
    for tab in view.tabs.as_deref().unwrap_or_default() {
        if !requests.contains(tab.as_str()) || !seen.insert(tab) {
            return Err(Failure::usage(
                "Each tab must refer to a different request in this workspace.",
            ));
        }
    }
    Ok(())
}

fn validate(library: &Library) -> Result<(), Failure> {
    let active = library.active_workspace.as_deref().unwrap_or_default();
    if (!library.workspaces.is_empty() || !active.is_empty())
        && !library
            .workspaces
            .iter()
            .any(|w| w.archived != Some(true) && (active.is_empty() || active == w.id))
    {
        return Err(Failure::usage("Keep an unarchived workspace active."));
    }
    validate_workspaces(&library.workspaces)
}

pub(super) fn validate_workspaces(workspaces: &[Workspace]) -> Result<(), Failure> {
    visit(workspaces, &mut |_, rows, names| {
        rows.iter()
            .try_for_each(|row| credentials(private(row, names), &row.value))
    })
}

type Variables<'a> = dyn FnMut(&str, &[Pair], &HashSet<String>) -> Result<(), Failure> + 'a;

/// Checks everything but the variables, which `variables` gets with the names sent as credentials.
fn visit(workspaces: &[Workspace], variables: &mut Variables) -> Result<(), Failure> {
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
    for workspace in workspaces {
        check(&workspace.id, &workspace.name)?;
        validate_view(workspace)?;
        if let Some(defaults) = &workspace.defaults {
            defaults.validate().map_err(Failure::usage)?;
        }
        let mut preset_secrets = HashSet::new();
        for preset in &workspace.presets {
            match preset {
                Preset::Headers { rows, .. } => {
                    header_credentials(rows)?;
                    preset_secrets.extend(
                        rows.iter()
                            .filter(|r| credential_header(&r.key, &r.description))
                            .filter_map(|r| placeholder_name(&r.value).map(str::to_owned)),
                    );
                }
                Preset::Params { rows, .. } => encoded_rows(rows, &mut preset_secrets)?,
            }
        }
        let mut environment_secrets = preset_secrets.clone();
        for collection in &workspace.collections {
            check(&collection.id, &collection.name)?;
            let valid_path = |file: &str| {
                !file.trim().is_empty()
                    && Path::new(file)
                        .components()
                        .all(|part| matches!(part, std::path::Component::Normal(_)))
            };
            let valid_source = |project: &str, session: &str, file: &str| {
                !project.trim().is_empty() && !session.trim().is_empty() && valid_path(file)
            };
            if collection
                .source
                .as_ref()
                .is_some_and(|s| !valid_source(&s.project, &s.session, &s.file))
                || collection.origin.as_ref().is_some_and(|s| {
                    !valid_source(&s.project, &s.session, &s.file)
                        || s.owners.values().any(|path| !valid_path(path))
                })
            {
                return Err(Failure::usage(
                    "A collection source needs a project, session and relative file path.",
                ));
            }
            let mut names = preset_secrets.clone();
            names.extend(
                credential_names(&collection.requests)
                    .into_iter()
                    .map(str::to_owned),
            );
            for rule in collection.authorization.values() {
                if let super::AuthorizationRule::Header(header) = rule {
                    names.insert(
                        authorization_name(header)
                            .map_err(Failure::usage)?
                            .to_owned(),
                    );
                }
            }
            for request in &collection.requests {
                check(&request.id, &request.name)?;
                request.validate().map_err(Failure::usage)?;
                header_credentials(&request.headers)?;
                encoded_rows(&request.params, &mut names)?;
                if let Some(draft) = &request.body_draft {
                    encoded_rows(draft.form.as_deref().unwrap_or_default(), &mut names)?;
                    for part in draft.multipart.iter().flatten() {
                        if part.file != Some(true) && sensitive(&part.key) {
                            credentials(true, &part.value)?;
                            if let Some(name) = placeholder_name(&part.value) {
                                names.insert(name.to_owned());
                            }
                        }
                    }
                }
                if let Some((_, query)) = request
                    .url
                    .split('#')
                    .next()
                    .unwrap_or_default()
                    .split_once('?')
                {
                    query_credentials(query, &mut names)?;
                }
                if url::Url::parse(&request.url)
                    .is_ok_and(|url| !url.username().is_empty() || url.password().is_some())
                {
                    return Err(Failure::usage("Remove credentials from the request URL."));
                }
            }
            variables(&collection.id, &collection.variables, &names)?;
            environment_secrets.extend(names);
        }
        for environment in &workspace.environments {
            check(&environment.id, &environment.name)?;
            variables(
                &environment.id,
                &environment.variables,
                &environment_secrets,
            )?;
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
    if library.import_undo.is_some()
        || library.undo_unavailable.is_some()
        || library.secrets_unavailable.is_some()
    {
        return Err(Failure::new(
            "invalid_config",
            "Invalid API Studio recovery data.",
        ));
    }
    validate(&library)?;
    Ok(library)
}

pub(super) fn list(path: &Path) -> Result<Library, Failure> {
    let value = read_json(path)
        .ok_or_else(|| Failure::new("invalid_config", "Cannot read the API Studio library."))?;
    decode(value.as_ref())
}

pub(super) fn reopen(path: &Path, profile: &str) -> Result<Library, Failure> {
    let mut library = list(path)?;
    if let Some(sealed) = library.sealed_undo.take() {
        match super::kept::recovery::open(profile, &sealed, library.revision, &library.workspaces) {
            Ok(checkpoint) => library.import_undo = Some(checkpoint),
            Err(_) => library.undo_unavailable = Some(true),
        }
    }
    Ok(library)
}

/// With `secrets`, credentials in variables go there and never into the library's own file.
pub(super) fn save(
    path: &Path,
    mut library: Library,
    profile: &str,
    secrets: Option<&Store>,
) -> Result<Library, Failure> {
    if library.sealed_undo.is_some()
        || library.undo_unavailable.is_some()
        || library.secrets_unavailable.is_some()
    {
        return Err(Failure::usage("Reload the library before saving."));
    }
    let taken = match secrets {
        Some(store) => Some((store, secrets::take(store, &mut library)?)),
        None => None,
    };
    validate(&library)?;
    let mut gone = None;
    let saved = change_json(path, |current| {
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
        let mut undo = library.import_undo.take();
        if let Some(checkpoint) = &mut undo {
            match super::kept::recovery::seal(
                profile,
                checkpoint,
                library.revision,
                &library.workspaces,
            ) {
                Ok(sealed) => library.sealed_undo = Some(sealed),
                Err(error) => return Change::Fail(error),
            }
        }
        if let Some((store, taken)) = &taken {
            match secrets::keep(store, taken, &old.workspaces, &library) {
                Ok(left) => gone = left,
                Err(error) => return Change::Fail(error),
            }
        }
        let disk = json!(library);
        library.sealed_undo = None;
        library.import_undo = undo;
        Change::Next(disk, library)
    })
    .ok_or_else(|| {
        Failure::internal("Cannot update the API library. Check the file and retry.")
    })??;
    if let (Some((store, taken)), Some(gone)) = (taken, gone) {
        secrets::settle(store, taken, &gone);
    }
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::import;

    #[test]
    fn import_guard_keeps_header_credentials_send_only_in_both_scopes() {
        let preview = import::parse(r#"{
            "info":{"name":"Shop"},
            "variable":[{"key":"login","value":"private"},{"key":"pin","value":"other"}],
            "item":[
                {"request":{"url":"{{host}}/a","header":[{"key":"Authorization","value":"Basic {{ login }}"}],
                    "body":{"mode":"raw","raw":"{}","options":{"raw":{"language":"json"}}}}},
                {"request":{"url":"{{host}}/b","header":[{"key":"X-API-Key","value":"{{pin}}"},
                    {"key":"content-type","value":"application/custom"}],
                    "body":{"mode":"raw","raw":"{}","options":{"raw":{"language":"json"}}}}}
            ]
        }"#).unwrap();
        let c = &preview.collections[0];
        assert!(
            c.variables
                .iter()
                .all(|row| row.value.is_empty() && !row.enabled)
        );
        assert!(!preview.warnings.is_empty());
        assert_eq!(c.requests[0].headers[1].value, "application/json");
        assert_eq!(c.requests[1].headers.len(), 2);
        assert_eq!(c.requests[1].headers[1].value, "application/custom");

        let mut library: Library = serde_json::from_value(json!({
            "revision":0,"workspaces":[{"name":"Lab","id":"w","collections":preview.collections,
                "environments":[{"id":"e","name":"Local","variables":[]}]
            }]
        }))
        .unwrap();
        assert!(validate(&library).is_ok());
        let mut literal = c.variables[0].clone();
        literal.value = "private".into();
        library.workspaces[0].environments[0]
            .variables
            .push(literal);
        assert!(validate(&library).is_err());
        library.workspaces[0].environments.clear();
        library.workspaces[0].collections[0].variables[1].value = "other".into();
        assert!(validate(&library).is_err());
    }
}
