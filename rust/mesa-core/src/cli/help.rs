//! `mesa help`: the command list, or with --agent an index of command families, one command's or
//! family's section, or with --all the full reference as Markdown, from the CLI's command table
//! (commands.json); the data is the reference either way (help/reference.ts), one command's when named.

use std::process::ExitCode;

use cli_help::port;
use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::cli::table::table;

pub fn answer(call: &Call) -> Option<ExitCode> {
    // What the help port throws on a table it cannot read (JS's TypeError) is internal.
    Some(help(call).unwrap_or_else(|e| fail(call.json, "internal", &e)))
}

fn help(call: &Call) -> Result<ExitCode, String> {
    let table = table();
    let reference: Vec<Value> = table
        .commands()
        .iter()
        .map(reference)
        .collect::<Result<_, _>>()?;
    let asked = call.rest("command").join(" ");
    let agent = call.values.given("agent");
    if !agent && (!asked.is_empty() || call.values.given("all")) {
        return Ok(usage_error(call.json, "a command and --all need --agent"));
    }
    if agent && !asked.is_empty() {
        // One family (its first word) or one full command, as the full reference words it.
        let family: Vec<&Value> = reference
            .iter()
            .filter(|c| first_word(c) == asked)
            .collect();
        let named: Vec<&Value> = reference
            .iter()
            .filter(|c| c["name"] == asked.as_str())
            .collect();
        let (text, members) = match (family.len(), named.as_slice()) {
            (0, []) => {
                let message = format!("no command {asked}: mesa help --agent lists them");
                return Ok(fail(call.json, "not_found", &message));
            }
            (0 | 1, [one]) => (section(one)?, named.clone()),
            _ => (family_section(&asked, &family)?, family),
        };
        let data = Value::Array(members.into_iter().cloned().collect());
        return Ok(say_data(call.json, &data, &text));
    }
    if agent && !call.values.given("all") {
        // The index's data is the families too, so --json never carries the whole reference.
        let data: Vec<Value> = families(&reference)
            .into_iter()
            .map(|(family, members)| {
                let names: Vec<&Value> = members.iter().map(|c| &c["name"]).collect();
                json!({"family": family, "commands": names})
            })
            .collect();
        let text = index(&reference, &table.globals);
        return Ok(say_data(call.json, &Value::Array(data), &text));
    }
    let text = if agent {
        markdown(&reference, &table.globals)?
    } else {
        port::main_help(table.commands.clone(), table.globals.clone())?
    };
    Ok(say_data(call.json, &Value::Array(reference), &text))
}

/// A command's family: the first word of its name.
fn first_word(c: &Value) -> String {
    text(&c["name"])
        .split(' ')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// The reference's families in order, each with its commands.
fn families(reference: &[Value]) -> Vec<(String, Vec<&Value>)> {
    let mut groups: Vec<(String, Vec<&Value>)> = Vec::new();
    for c in reference {
        let group = first_word(c);
        match groups.iter_mut().find(|(g, _)| *g == group) {
            Some((_, members)) => members.push(c),
            None => groups.push((group, vec![c])),
        }
    }
    groups
}

/// `mesa help --agent`: one line per family with its subcommands, ending with how to read one,
/// so an agent never reads the whole reference to find one flag (#1446).
fn index(reference: &[Value], globals: &Value) -> String {
    let global: Vec<String> = flag_entries(Some(globals))
        .iter()
        .map(|f| format!("--{}", text(&f["name"])))
        .collect();
    let mut lines = vec![
        "# mesa commands".to_owned(),
        String::new(),
        format!(
            "Each command family, with its subcommands. Global flags: {}.",
            global.join(", ")
        ),
        String::new(),
    ];
    for (group, members) in families(reference) {
        let prefix = format!("{group} ");
        let subs: Vec<String> = members
            .iter()
            .filter_map(|c| text(&c["name"]).strip_prefix(&prefix).map(str::to_owned))
            .collect();
        lines.push(if subs.is_empty() {
            format!("- {group}")
        } else {
            format!("- {group}: {}", subs.join(", "))
        });
    }
    lines.push(String::new());
    lines.push("Run `mesa help --agent <command>` for one command or family (its usage, flags and example), or `mesa help --agent --all` for every command.".into());
    lines.push(String::new());
    lines.join("\n")
}

/// One family's section of the reference: its heading, then each command's.
fn family_section(group: &str, members: &[&Value]) -> Result<String, String> {
    let mut lines = vec![format!("## {group}")];
    for c in members {
        lines.push(String::new());
        lines.push(section(c)?);
    }
    Ok(lines.join("\n"))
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

fn flag_word(f: &Value) -> Result<String, String> {
    let word = port::flag_word(text(&f["name"]), f["type"].clone())?;
    Ok(text(&word))
}

/// A string of the command table, empty where it holds none.
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// `commandReference` for one command: its synopsis with every flag, args and flags as data.
fn reference(c: &Value) -> Result<Value, String> {
    let flags = flag_entries(c.get("flags"));
    let mut words = vec!["mesa".to_owned(), text(&c["name"])];
    for w in port::arg_words(c.clone())?.as_array().into_iter().flatten() {
        words.push(text(w));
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
            let spec = spec.as_str().unwrap_or_default();
            let (name, optional) = match (spec.strip_suffix("..."), spec.strip_suffix('?')) {
                (Some(name), _) | (None, Some(name)) => (name, true),
                (None, None) => (spec, false),
            };
            json!({"name": name, "required": !optional})
        })
        .collect();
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
    Ok(Value::Object(entry))
}

/// JS template interpolation of a string that may be missing.
fn shown(v: &Value) -> String {
    v.as_str()
        .map_or_else(|| "undefined".to_owned(), str::to_owned)
}

fn flag_items(flags: &[Value]) -> Result<Vec<String>, String> {
    flags
        .iter()
        .map(|f| {
            let required = if f["required"] == true {
                " (required)"
            } else {
                ""
            };
            Ok(format!(
                "- `{}`{required}: {}",
                flag_word(f)?,
                shown(&f["description"])
            ))
        })
        .collect()
}

/// `referenceMarkdown`: the preamble, the global flags, then one section per first word.
fn markdown(reference: &[Value], globals: &Value) -> Result<String, String> {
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
    for (group, members) in families(reference) {
        lines.push(String::new());
        lines.push(family_section(&group, &members)?);
    }
    lines.push(String::new());
    Ok(lines.join("\n"))
}

/// One command's section of the reference: its usage, summary, flags and example.
fn section(c: &Value) -> Result<String, String> {
    let mut section = vec![
        format!("### `{}`", shown(&c["usage"])),
        String::new(),
        shown(&c["description"]),
        String::new(),
    ];
    let flags = c["flags"].as_array().map(Vec::as_slice).unwrap_or_default();
    if !flags.is_empty() {
        section.extend(flag_items(flags)?);
        section.push(String::new());
    }
    section.push(format!("Example: `{}`", shown(&c["example"])));
    Ok(section.join("\n"))
}
