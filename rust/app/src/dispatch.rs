//! `dispatch` in packages/cli/src/cli.ts, up to the command's own `run`: `--version`, the command
//! list, an unknown command, `--help`, then the positionals bound to the command's arguments and
//! its required flags checked. Every unit's glue starts here; argv this parser is unsure of, or a
//! renamed command, is `None`, for the original.

use std::process::ExitCode;

use cli_help::port;
use serde_json::Value;

use crate::args::{self, Parsed};
use crate::output::{json_requested, say, usage_error};
use crate::table::{table, takes_string};

/// What the prelude did with argv.
pub enum Step {
    /// It answered: help, the version, or a usage error.
    Answered(ExitCode),
    /// The command runs, with these arguments.
    Run(Call),
}

/// A command about to run: its name, bound arguments, parsed flags and whether `--json` was asked.
#[derive(Clone)]
pub struct Call {
    pub name: String,
    pub args: Vec<(String, Bound)>,
    pub values: Parsed,
    pub json: bool,
}

/// One declared argument's value: a word, or the rest of the words (`more...`).
#[derive(Clone)]
pub enum Bound {
    One(String),
    Rest(Vec<String>),
}

impl Call {
    /// A one-word argument, when it was given.
    pub fn one(&self, name: &str) -> Option<&str> {
        self.args.iter().find_map(|(n, b)| match b {
            Bound::One(v) if n == name => Some(v.as_str()),
            _ => None,
        })
    }

    /// A required one-word argument: the prelude has refused a call without it.
    pub fn arg(&self, name: &str) -> &str {
        self.one(name).unwrap_or_default()
    }

    /// A required flag's value: the prelude has refused a call without it.
    pub fn flag(&self, name: &str) -> &str {
        self.values.value(name).unwrap_or_default()
    }

    /// A `words...` argument; empty when none were given.
    pub fn rest(&self, name: &str) -> &[String] {
        self.args
            .iter()
            .find_map(|(n, b)| match b {
                Bound::Rest(v) if n == name => Some(v.as_slice()),
                _ => None,
            })
            .unwrap_or_default()
    }
}

/// The arguments of the process, as UTF-8; `None` sends a non-UTF-8 argv to the original.
pub fn argv() -> Option<Vec<String>> {
    std::env::args_os()
        .skip(1)
        .map(|a| a.into_string().ok())
        .collect()
}

pub fn prelude(args: &[String]) -> Option<Step> {
    let table = table();
    let global = |name: &str| takes_string(Some(&table.globals), name);
    // A first, loose pass finds the command wherever the global flags sit.
    let words = args::parse(args, &global, false).ok()?.positionals;
    if words.first().is_some_and(|w| table.renamed.contains_key(w)) {
        return None;
    }
    let command = table.find(&words);
    let flags = command.and_then(|c| c.get("flags"));
    let json = json_requested(args);
    let values = match args::parse(
        args,
        &|name| global(name).or_else(|| takes_string(flags, name)),
        true,
    ) {
        Ok(values) => values,
        Err(Some(message)) => return Some(Step::Answered(usage_error(json, &message))),
        Err(None) => return None,
    };
    if values.given("version") {
        return Some(Step::Answered(say(json, &table.version)));
    }
    if words.is_empty() {
        let text = port::main_help(table.commands.clone(), table.globals.clone()).ok()?;
        return Some(Step::Answered(say(json, &text)));
    }
    let Some(command) = command else {
        let message = port::group_usage(words[0].clone(), table.commands.clone()).ok()?;
        return Some(Step::Answered(usage_error(json, &message)));
    };
    if values.given("help") {
        let text = port::command_help(
            command.clone(),
            table.commands.clone(),
            table.globals.clone(),
        )
        .ok()?;
        return Some(Step::Answered(say(json, &text)));
    }
    let name = command.get("name")?.as_str()?;
    let given = values
        .positionals
        .get(name.split(' ').count()..)
        .unwrap_or_default();
    let args = match bind(command, given) {
        Ok(args) => args,
        Err(()) => {
            let message =
                port::usage_with_subcommands(command.clone(), table.commands.clone()).ok()?;
            return Some(Step::Answered(usage_error(json, &message)));
        }
    };
    if let Some(missing) = missing_flag(command, &values) {
        let usage = port::usage(command.clone()).ok()?;
        let message = format!("--{missing} is required. {}", usage.as_str()?);
        return Some(Step::Answered(usage_error(json, &message)));
    }
    if let Some(code) = crate::served::refusal(name, |f| values.given(f), json) {
        return Some(Step::Answered(code));
    }
    Some(Step::Run(Call {
        name: name.to_owned(),
        args,
        values,
        json,
    }))
}

/// `bindArgs`: positionals to the declared argument names, the rest of them to a last `words...`;
/// too few or too many is the command's usage.
fn bind(command: &Value, given: &[String]) -> Result<Vec<(String, Bound)>, ()> {
    // A spec: its name, whether it is optional, and whether it takes the rest (parseArgSpec).
    let mut specs: Vec<(&str, bool, bool)> = command
        .get("args")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .map(|spec| {
            if let Some(name) = spec.strip_suffix("...") {
                (name, true, true)
            } else if let Some(name) = spec.strip_suffix('?') {
                (name, true, false)
            } else {
                (spec, false, false)
            }
        })
        .collect();
    let rest = if specs.last().is_some_and(|s| s.2) {
        specs.pop()
    } else {
        None
    };
    let required = specs.iter().filter(|s| !s.1).count();
    if given.len() < required || (rest.is_none() && given.len() > specs.len()) {
        return Err(());
    }
    let mut args: Vec<(String, Bound)> = given
        .iter()
        .zip(&specs)
        .map(|(value, spec)| (spec.0.to_owned(), Bound::One(value.clone())))
        .collect();
    if let Some(rest) = rest {
        let words = given.get(specs.len()..).unwrap_or_default().to_vec();
        args.push((rest.0.to_owned(), Bound::Rest(words)));
    }
    Ok(args)
}

/// `checkRequiredFlags`: the first required flag, in the order declared, that was not given.
fn missing_flag<'a>(command: &'a Value, values: &Parsed) -> Option<&'a str> {
    command
        .get("flags")?
        .as_object()?
        .iter()
        .find(|(name, flag)| {
            flag.get("required").and_then(Value::as_bool) == Some(true) && !values.given(name)
        })
        .map(|(name, _)| name.as_str())
}
