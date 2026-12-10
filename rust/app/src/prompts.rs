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
            if !name.is_ascii() || !valid(name, text) {
                return None;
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
                let key = name.to_ascii_lowercase();
                let at = list.iter().position(|item| {
                    item["name"].as_str().map(str::to_ascii_lowercase) == Some(key.clone())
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
            if !name.is_ascii() {
                return None;
            }
            let file = crate::profile::path(call, "prompts")?;
            let found = change_json::<(), ()>(Path::new(&file), |current| match current {
                None => Change::Fail(()),
                Some(list) => match saved(list) {
                    Some(list)
                        if !list.iter().any(|item| {
                            item["name"]
                                .as_str()
                                .is_some_and(|n| n.eq_ignore_ascii_case(name))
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

/// SavedPromptSchema's limits, in UTF-16 units as zod counts them; `name` already trimmed.
fn valid(name: &str, text: &str) -> bool {
    let units = |s: &str| s.encode_utf16().count();
    (1..=80).contains(&units(name)) && (1..=20_000).contains(&units(text))
}

/// The saved prompts as ListSchema parses them (names trimmed, `{name, text}` in that order);
/// `None` for a list this does not judge: off the schema, or a name outside ASCII.
fn saved(list: &Value) -> Option<Vec<Value>> {
    let mut parsed = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for item in list.as_array()? {
        let item = item.as_object()?;
        if item.len() != 2 {
            return None;
        }
        let name = js_trim(item.get("name")?.as_str()?);
        let text = item.get("text")?.as_str()?;
        if !name.is_ascii() || !valid(name, text) {
            return None;
        }
        let key = name.to_ascii_lowercase();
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
        assert_eq!(saved(&json!([{"name": "é", "text": "x"}])), None);
        assert_eq!(saved(&json!([{"name": "a", "text": ""}])), None);
    }
}
