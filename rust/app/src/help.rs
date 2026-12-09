//! `mesa help`: the command list, or with --agent the full reference as Markdown, from the CLI's
//! command table (commands.json); the data is the reference either way (help/reference.ts).

use std::process::ExitCode;

use cli_help::port;
use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::say_data;
use crate::table::table;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let table = table();
    let reference: Vec<Value> = table
        .commands()
        .iter()
        .map(reference)
        .collect::<Option<_>>()?;
    let text = if call.values.given("agent") {
        markdown(&reference, &table.globals)?
    } else {
        port::main_help(table.commands.clone(), table.globals.clone()).ok()?
    };
    Some(say_data(call.json, &Value::Array(reference), &text))
}

/// `flagEntries`: each flag's name, type, whether it is required, and its description.
fn flag_entries(flags: Option<&Value>) -> Vec<Value> {
    let Some(Value::Object(flags)) = flags else {
        return Vec::new();
    };
    flags
        .iter()
        .map(|(name, f)| {
            let mut entry = Map::new();
            entry.insert("name".into(), json!(name));
            entry.insert("type".into(), f["type"].clone());
            entry.insert(
                "required".into(),
                json!(f["required"].as_bool().unwrap_or(false)),
            );
            if let Some(d) = f.get("description") {
                entry.insert("description".into(), d.clone());
            }
            Value::Object(entry)
        })
        .collect()
}

fn flag_word(f: &Value) -> Option<String> {
    let word = port::flag_word(f["name"].as_str()?.to_owned(), f["type"].clone()).ok()?;
    Some(word.as_str()?.to_owned())
}

/// `commandReference` for one command: its synopsis with every flag, args and flags as data.
fn reference(c: &Value) -> Option<Value> {
    let flags = flag_entries(c.get("flags"));
    let mut words = vec!["mesa".to_owned(), c["name"].as_str()?.to_owned()];
    for w in port::arg_words(c.clone()).ok()?.as_array()? {
        words.push(w.as_str()?.to_owned());
    }
    for f in &flags {
        let word = flag_word(f)?;
        words.push(if f["required"] == true {
            word
        } else {
            format!("[{word}]")
        });
    }
    let args: Vec<Value> = c
        .get("args")
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|spec| {
            let spec = spec.as_str()?;
            let (name, optional) = match (spec.strip_suffix("..."), spec.strip_suffix('?')) {
                (Some(name), _) | (None, Some(name)) => (name, true),
                (None, None) => (spec, false),
            };
            Some(json!({"name": name, "required": !optional}))
        })
        .collect::<Option<_>>()?;
    let mut entry = Map::new();
    entry.insert("name".into(), c["name"].clone());
    entry.insert("usage".into(), json!(words.join(" ")));
    if let Some(summary) = c.get("summary") {
        entry.insert("description".into(), summary.clone());
    }
    entry.insert("args".into(), Value::Array(args));
    entry.insert("flags".into(), Value::Array(flags));
    if let Some(example) = c.get("example") {
        entry.insert("example".into(), example.clone());
    }
    Some(Value::Object(entry))
}

/// JS template interpolation of a string that may be missing.
fn shown(v: &Value) -> String {
    v.as_str()
        .map_or_else(|| "undefined".to_owned(), str::to_owned)
}

fn flag_items(flags: &[Value]) -> Option<Vec<String>> {
    flags
        .iter()
        .map(|f| {
            let required = if f["required"] == true {
                " (required)"
            } else {
                ""
            };
            Some(format!(
                "- `{}`{required}: {}",
                flag_word(f)?,
                shown(&f["description"])
            ))
        })
        .collect()
}

/// `referenceMarkdown`: the preamble, the global flags, then one section per first word.
fn markdown(reference: &[Value], globals: &Value) -> Option<String> {
    let mut groups: Vec<(String, Vec<&Value>)> = Vec::new();
    for c in reference {
        let group = c["name"].as_str()?.split(' ').next()?.to_owned();
        match groups.iter_mut().find(|(g, _)| *g == group) {
            Some((_, members)) => members.push(c),
            None => groups.push((group, vec![c])),
        }
    }
    let mut lines: Vec<String> = vec![
        "# mesa command reference".into(),
        String::new(),
        "Every mesa command, generated from the CLI's own command table. In a usage line `<x>` is required and `[x]` is optional; every argument is a string, and `[x...]` takes the rest of the words (put `--` before them when one starts with `-`).".into(),
        String::new(),
        "With `--json`, a command prints one envelope on stdout: `{\"ok\":true,\"data\":...}`, or `{\"ok\":false,\"error\":{\"code\":...,\"message\":...}}`. A nonzero exit code means it failed, or that it found a problem it reports in `data`.".into(),
        String::new(),
        "Global flags go before or after the command:".into(),
        String::new(),
    ];
    lines.extend(flag_items(&flag_entries(Some(globals)))?);
    for (group, members) in groups {
        lines.push(String::new());
        lines.push(format!("## {group}"));
        for c in members {
            lines.push(String::new());
            let mut section = vec![
                format!("### `{}`", shown(&c["usage"])),
                String::new(),
                shown(&c["description"]),
                String::new(),
            ];
            let flags = c["flags"].as_array()?;
            if !flags.is_empty() {
                section.extend(flag_items(flags)?);
                section.push(String::new());
            }
            section.push(format!("Example: `{}`", shown(&c["example"])));
            lines.push(section.join("\n"));
        }
    }
    lines.push(String::new());
    Some(lines.join("\n"))
}
