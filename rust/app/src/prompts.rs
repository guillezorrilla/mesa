//! `promptsService`: saving and removing a profile's saved prompts, under prompts.json's lock.
//! A list or a name whose rules are the original's (outside ASCII, off the schema) falls back.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};
use crate::schema::js_trim;
use crate::state::{Change, change_json};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        // SavedPromptSchema first, then the profile, then the list under its lock.
        "prompts save" => {
            let name = js_trim(call.one("name")?);
            let text = call.one("text")?;
            if let Some(code) = invalid(json, name, text) {
                return Some(code);
            }
            let replace = call.values.given("replace");
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let file = crate::profile::path(call, "prompts")?;
            let prompt = json!({"name": name, "text": text});
            let saved = change_json(Path::new(&file), |current| {
                let mut list = match current {
                    None => Vec::new(),
                    Some(value) => match saved(value) {
                        Some(list) => list,
                        None => return Change::Original,
                    },
                };
                let key = name.to_lowercase();
                let at = list.iter().position(|item| {
                    item["name"].as_str().map(str::to_lowercase) == Some(key.clone())
                });
                match at {
                    Some(_) if !replace => return Change::Fail(()),
                    Some(at) => list[at] = prompt.clone(),
                    None => list.push(prompt.clone()),
                }
                Change::Next(Value::Array(list), ())
            })?;
            Some(match saved {
                Ok(()) => say_data(json, &prompt, &format!("Saved {name}")),
                Err(()) => usage_error(json, &format!("saved prompt {name} already exists")),
            })
        }
        "prompts remove" => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let name = call.one("name")?;
            let file = crate::profile::path(call, "prompts")?;
            let found = change_json::<(), ()>(Path::new(&file), |current| match current {
                None => Change::Fail(()),
                Some(list) => match saved(list) {
                    Some(list)
                        if !list.iter().any(|item| {
                            item["name"]
                                .as_str()
                                .is_some_and(|n| n.to_lowercase() == name.to_lowercase())
                        }) =>
                    {
                        Change::Fail(())
                    }
                    _ => Change::Original,
                },
            })?;
            found.err()?;
            Some(fail(
                json,
                "not_found",
                &format!("saved prompt {name} not found"),
            ))
        }
        _ => None,
    }
}

/// `promptsService.list` after ctx.open(): prompts.json's list, `[]` with no file; `None` for
/// a file the original judges.
pub fn list(file: &Path) -> Option<Vec<Value>> {
    if !file.exists() {
        return Some(Vec::new());
    }
    saved(&serde_json::from_slice(&std::fs::read(file).ok()?).ok()?)
}

/// parseWith(SavedPromptSchema)'s invalid_config for a name or text out of its limits.
fn invalid(json: bool, name: &str, text: &str) -> Option<ExitCode> {
    let units = |s: &str| s.encode_utf16().count();
    let limit = |field: &'static str, n: usize, max: usize| match n {
        0 => Some((
            field,
            "Too small: expected string to have >=1 characters".to_string(),
        )),
        n if n > max => Some((
            field,
            format!("Too big: expected string to have <={max} characters"),
        )),
        _ => None,
    };
    let issues: Vec<(&str, String)> = [
        limit("name", units(name), 80),
        limit("text", units(text), 20_000),
    ]
    .into_iter()
    .flatten()
    .collect();
    let (path, message) = issues.first()?;
    let details = json!({"issues": issues.iter().map(|(p, m)| json!({"path": p, "message": m})).collect::<Vec<_>>()});
    Some(crate::output::fail_with(
        json,
        "invalid_config",
        &format!("saved prompt: {path}: {message}"),
        Some(details),
    ))
}

/// SavedPromptSchema's limits, in UTF-16 units as zod counts them; `name` already trimmed.
fn valid(name: &str, text: &str) -> bool {
    let units = |s: &str| s.encode_utf16().count();
    (1..=80).contains(&units(name)) && (1..=20_000).contains(&units(text))
}

/// The saved prompts as ListSchema parses them (names trimmed, `{name, text}` in that order);
/// `None` for a list this does not judge: off the schema. toLocaleLowerCase is toLowerCase in
/// the default locale (collate.rs).
pub(crate) fn saved(list: &Value) -> Option<Vec<Value>> {
    let mut parsed = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for item in list.as_array()? {
        let item = item.as_object()?;
        if item.len() != 2 {
            return None;
        }
        let name = js_trim(item.get("name")?.as_str()?);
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
    fn saved_trims_names_and_refuses_what_it_cannot_judge() {
        let list = json!([{"name": " Review ", "text": "x"}]);
        assert_eq!(
            saved(&list),
            Some(vec![json!({"name": "Review", "text": "x"})])
        );
        assert_eq!(
            saved(&json!([{"name": "a", "text": "x"}, {"name": "A", "text": "y"}])),
            None
        );
        // Names that differ only past ASCII by case are one name, as toLowerCase reads them.
        let greek = json!([{"name": "\u{3a3}A", "text": "x"}, {"name": "\u{3c3}a", "text": "y"}]);
        assert_eq!(saved(&greek), None);
        assert_eq!(saved(&json!([{"name": "a", "text": ""}])), None);
    }
}
