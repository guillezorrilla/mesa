//! `promptsService`: saving and removing a profile's saved prompts, under prompts.json's lock.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::schema::{S, Text, check, invalid_config, obj, refine};
use crate::shared::state::{Change, change_json};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let file = crate::profile::context::path_of(call, "prompts");
    let file = Path::new(&file);
    let answered = if call.name == "prompts remove" {
        remove(call, file).map(|removed| {
            let name = &removed["name"];
            let text = format!("Removed {}", name.as_str().unwrap_or_default());
            say_data(json, &json!({"name": name}), &text)
        })
    } else {
        save(call, file).map(|saved| {
            let text = format!("Saved {}", saved["name"].as_str().unwrap_or_default());
            say_data(json, &saved, &text)
        })
    };
    Some(answered.unwrap_or_else(|failure| failure.answer(json)))
}

/// `save(name, text, replace)`: SavedPromptSchema first, then the profile, then the list under
/// its lock.
fn save(call: &Call, file: &Path) -> Result<Value, Failure> {
    let given = json!({"name": call.arg("name"), "text": call.arg("text")});
    let prompt = check(&prompt_schema(), Some(&given))
        .map_err(|issues| invalid_config("saved prompt", &issues))?
        .unwrap_or(given);
    opened(call)?;
    let replace = call.values.given("replace");
    let name = prompt["name"].as_str().unwrap_or_default().to_owned();
    let key = name.to_lowercase();
    changed(file, |mut prompts| {
        match prompts.iter().position(|p| named(p, &key)) {
            Some(_) if !replace => {
                let message = format!("saved prompt {name} already exists");
                return Err(Failure::new("usage", message));
            }
            Some(at) => prompts[at] = prompt.clone(),
            None => prompts.push(prompt.clone()),
        }
        Ok((prompts, prompt.clone()))
    })
}

/// `remove(name)`: the prompt taken out of the list under its lock.
fn remove(call: &Call, file: &Path) -> Result<Value, Failure> {
    opened(call)?;
    let name = call.arg("name");
    let key = name.to_lowercase();
    changed(file, |mut prompts| {
        let Some(at) = prompts.iter().position(|p| named(p, &key)) else {
            let message = format!("saved prompt {name} not found");
            return Err(Failure::new("not_found", message));
        };
        let removed = prompts.remove(at);
        Ok((prompts, removed))
    })
}

/// `ctx.open()`: the profile's config loads.
fn opened(call: &Call) -> Result<(), Failure> {
    match crate::profile::config::read(Path::new(&crate::profile::context::path_of(
        call, "config",
    )))? {
        Some(_) => Ok(()),
        None => {
            let file = crate::profile::context::path_of(call, "config");
            Err(Failure::new(
                "not_found",
                crate::profile::config::not_found(Path::new(&file)),
            ))
        }
    }
}

/// Whether a saved prompt has this lowercased name (toLocaleLowerCase in the default locale).
fn named(prompt: &Value, key: &str) -> bool {
    prompt["name"].as_str().map(str::to_lowercase).as_deref() == Some(key)
}

/// `update`: `change` on the parsed list under prompts.json's lock, the list written back.
pub(crate) fn changed(
    file: &Path,
    change: impl FnOnce(Vec<Value>) -> Result<(Vec<Value>, Value), Failure>,
) -> Result<Value, Failure> {
    let shown = file.display().to_string();
    let done = change_json(file, |current| {
        let prompts = match current.map(|value| parsed(value, &shown)).transpose() {
            Ok(prompts) => prompts.unwrap_or_default(),
            Err(failure) => return Change::Fail(failure),
        };
        match change(prompts) {
            Ok((next, out)) => Change::Next(Value::Array(next), out),
            Err(failure) => Change::Fail(failure),
        }
    });
    done.unwrap_or_else(|| Err(change_failure(file, "saved prompts")))
}

/// Why shared/state.rs `change_json` on `file` changed nothing (changeJson's throw): readJson's
/// invalid_config for text that is not JSON, withFileLock's locked for a lock another mesa holds
/// (`what` names the file), else the write's failure.
pub(crate) fn change_failure(file: &Path, what: &str) -> Failure {
    let shown = file.display().to_string();
    let lock = std::path::PathBuf::from(format!("{shown}.lock"));
    if crate::shared::state::read_json(file).is_none() {
        Failure::new("invalid_config", format!("{shown}: not valid JSON"))
    } else if lock.exists() {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        crate::shared::state::locked_by(what, &lock, &name)
    } else {
        Failure::internal(format!("{shown}: could not be written"))
    }
}

/// `promptsService.list` after ctx.open(): prompts.json's list, `[]` with no file; `None` for
/// a file that does not read.
pub fn list(file: &Path) -> Option<Vec<Value>> {
    list_read(file).ok()
}

/// `readJson(file, ListSchema) ?? []`, or what it throws.
pub fn list_read(file: &Path) -> Result<Vec<Value>, Failure> {
    let shown = file.display().to_string();
    match crate::shared::state::read_json(file) {
        Some(None) => Ok(Vec::new()),
        Some(Some(value)) => parsed(&value, &shown),
        None => Err(change_failure(file, "saved prompts")),
    }
}

/// SavedPromptSchema: a strict `{name, text}`, the name trimmed.
fn prompt_schema() -> S {
    let name = Text {
        trim: true,
        min: 1,
        max: 80,
    };
    let text = Text {
        trim: false,
        min: 1,
        max: 20_000,
    };
    obj(vec![("name", name), ("text", text)])
}

/// `parseSavedPrompts`: ListSchema's list (names trimmed, `{name, text}` in that order), or
/// parseWith's invalid_config.
fn parsed(value: &Value, file: &str) -> Result<Vec<Value>, Failure> {
    fn unique(list: &Value) -> bool {
        let names: Vec<String> = list
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| p["name"].as_str().unwrap_or_default().to_lowercase())
            .collect();
        let set: std::collections::HashSet<&String> = names.iter().collect();
        set.len() == names.len()
    }
    let schema = refine(
        crate::shared::formats::schema::list(prompt_schema()),
        vec![(unique, "saved prompt names must be unique", &[])],
    );
    check(&schema, Some(value))
        .map(|list| list.and_then(|l| l.as_array().cloned()).unwrap_or_default())
        .map_err(|issues| invalid_config(file, &issues))
}

/// SavedPromptSchema's limits, in UTF-16 units as zod counts them; `name` already trimmed.
fn valid(name: &str, text: &str) -> bool {
    let units = |s: &str| s.encode_utf16().count();
    (1..=80).contains(&units(name)) && (1..=20_000).contains(&units(text))
}

/// The saved prompts as ListSchema parses them (names trimmed, `{name, text}` in that order);
/// `None` for a list this does not judge: off the schema. toLocaleLowerCase is toLowerCase in
/// the default locale (shared/text/collate.rs).
pub(crate) fn saved(list: &Value) -> Option<Vec<Value>> {
    let mut parsed = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for item in list.as_array()? {
        let item = item.as_object()?;
        if item.len() != 2 {
            return None;
        }
        let name = crate::shared::formats::schema::js_trim(item.get("name")?.as_str()?);
        let text = item.get("text")?.as_str()?;
        if !valid(name, text) {
            return None;
        }
        let key = name.to_lowercase();
        if names.contains(&key) {
            return None;
        }
        names.push(key);
        parsed.push(json!({"name": name, "text": text}));
    }
    Some(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsed_trims_names_and_refuses_what_the_schema_refuses() {
        let list = json!([{"name": " Review ", "text": "x"}]);
        assert_eq!(
            parsed(&list, "f").ok(),
            Some(vec![json!({"name": "Review", "text": "x"})])
        );
        let twice = parsed(
            &json!([{"name": "a", "text": "x"}, {"name": "A", "text": "y"}]),
            "f",
        );
        assert_eq!(
            twice.err().map(|f| f.message),
            Some("f: (root): saved prompt names must be unique".into())
        );
        // Names that differ only past ASCII by case are one name, as toLowerCase reads them.
        let greek = json!([{"name": "\u{3a3}A", "text": "x"}, {"name": "\u{3c3}a", "text": "y"}]);
        assert!(parsed(&greek, "f").is_err());
        assert!(parsed(&json!([{"name": "a", "text": ""}]), "f").is_err());
    }
}
