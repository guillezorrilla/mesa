//! `dispatch` in packages/cli/src/cli.ts, up to the command's own `run`: `--version`, the command
//! list, an unknown command, `--help`, then the positionals bound to the command's arguments and
//! its required flags checked. Every unit's glue starts here; argv this parser is unsure of, or a
//! renamed command, is `None`, for the original.

use std::process::ExitCode;

use cli_help::port;
use serde_json::Value;

use crate::cli::args::{self, Parsed};
use crate::cli::output::{fail, json_requested, say, usage_error};
use crate::cli::table::{table, takes_string};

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

/// The arguments of the process, as UTF-8 (`args`).
pub fn argv() -> Option<Vec<String>> {
    Some(args())
}

/// The arguments of the process as process.argv holds them: bytes that are not UTF-8 as U+FFFD.
pub fn args() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

/// `prelude` for callers that still take an Option.
pub fn prelude(args: &[String]) -> Option<Step> {
    Some(step(args))
}

/// The words of `args` that are no flag, the command's first: found as `step` finds them.
pub fn command_words(args: &[String]) -> Vec<String> {
    let global = |name: &str| takes_string(Some(&table().globals), name);
    let loose = args::parse(args, &global, false);
    loose.map(|loose| loose.positionals).unwrap_or_default()
}

/// What the prelude does with argv: an answer, or the command to run.
pub fn step(args: &[String]) -> Step {
    let table = table();
    let global = |name: &str| takes_string(Some(&table.globals), name);
    let json = json_requested(args);
    // A first, loose pass finds the command wherever the global flags sit.
    let loose = match args::parse(args, &global, false) {
        Ok(loose) => loose,
        Err(message) => return Step::Answered(unparsed(json, message)),
    };
    let words = &loose.positionals;
    // renamedUsage, before the strict parse; --version wins.
    if let Some(now) = words.first().and_then(|w| table.renamed.get(w)) {
        if loose.given("version") {
            return Step::Answered(say(json, &table.version));
        }
        let message = renamed_usage(args, &global, now.as_str().unwrap_or_default());
        return Step::Answered(usage_error(json, &message));
    }
    let command = table.find(words);
    let flags = command.and_then(|c| c.get("flags"));
    let args = &shares_last(command, args);
    let values = match args::parse(
        args,
        &|name| global(name).or_else(|| takes_string(flags, name)),
        true,
    ) {
        Ok(values) => values,
        Err(message) => return Step::Answered(unparsed(json, message)),
    };
    if values.given("version") {
        return Step::Answered(say(json, &table.version));
    }
    if words.is_empty() {
        let text = port::main_help(table.commands.clone(), table.globals.clone());
        return Step::Answered(said(json, text));
    }
    let Some(command) = command else {
        let message = port::group_usage(words[0].clone(), table.commands.clone());
        return Step::Answered(refused(json, message));
    };
    if values.given("help") {
        let text = port::command_help(
            command.clone(),
            table.commands.clone(),
            table.globals.clone(),
        );
        return Step::Answered(said(json, text));
    }
    // INFALLIBLE: every command in commands.json has a string name.
    let name = command["name"].as_str().expect("a command's name");
    let given = values
        .positionals
        .get(name.split(' ').count()..)
        .unwrap_or_default();
    let args = match bind(command, given) {
        Ok(args) => args,
        Err(()) => {
            let message = port::usage_with_subcommands(command.clone(), table.commands.clone());
            return Step::Answered(refused(json, message));
        }
    };
    if let Some(missing) = missing_flag(command, &values) {
        let message = port::usage(command.clone()).map(|usage| {
            format!(
                "--{missing} is required. {}",
                usage.as_str().unwrap_or_default()
            )
        });
        return Step::Answered(refused(json, message));
    }
    if let Some(code) = crate::serve::served::refusal(name, |f| values.given(f), json) {
        return Step::Answered(code);
    }
    let call = Call {
        name: name.to_owned(),
        args,
        values,
        json,
    };
    if name == "automations tick" {
        // Before the gate, which a broken file closes: that it broke is to be known.
        crate::audit::records::rules_seen::look(&call);
        // A fresh profile's tick does nothing else, and the sign-in is every profile's.
        if let Ok(Some(managed)) = crate::profile::managed::current() {
            crate::signin::keep(&call, &managed, false);
        }
    }
    if let Err(failure) = crate::profile::managed::gate::check(&call) {
        let code = failure.answer(json);
        crate::profile::managed::receipt::after(&call, Some(code));
        return Step::Answered(code);
    }
    Step::Run(call)
}

/// `args` of a command on a share of this Mac, an id that starts with a dash after a `--`: one in 64
/// does, and no option looks like one.
fn shares_last(command: Option<&Value>, args: &[String]) -> Vec<String> {
    let takes_id =
        command.is_some_and(|c| c["name"] == "share remove" || c["name"] == "share link");
    let is_id = |arg: &String| arg.starts_with('-') && crate::sessions::share::link::is_id(arg);
    if !takes_id || args.iter().any(|arg| arg == "--") {
        return args.to_vec();
    }
    let (ids, mut rest): (Vec<_>, Vec<_>) = args.iter().cloned().partition(is_id);
    if !ids.is_empty() {
        rest.push("--".to_owned());
        rest.extend(ids);
    }
    rest
}

/// cli-help's text, said; its error is a table it cannot read, an internal one.
fn said(json: bool, text: Result<String, String>) -> ExitCode {
    match text {
        Ok(text) => say(json, &text),
        Err(e) => fail(json, "internal", &e),
    }
}

/// cli-help's usage text, as a usage error.
fn refused(json: bool, message: Result<impl AsRef<str>, String>) -> ExitCode {
    match message {
        Ok(message) => usage_error(json, message.as_ref()),
        Err(e) => fail(json, "internal", &e),
    }
}

/// What parseArgs throws, as a usage error; a case cli/args.rs does not word gets a plain one.
fn unparsed(json: bool, message: Option<String>) -> ExitCode {
    let message = message.unwrap_or_else(|| "Option arguments do not parse".to_owned());
    usage_error(json, &message)
}

/// `renamedUsage`: argv with its first positional (as the loose parse finds it) renamed.
fn renamed_usage(args: &[String], global: &dyn Fn(&str) -> Option<bool>, now: &str) -> String {
    let mut first = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            first = (i + 1 < args.len()).then_some(i + 1);
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            // A string option without an inline value takes the next word.
            if !long.contains('=') && global(long) == Some(true) {
                i += 1;
            }
        } else if arg.len() < 2 || !arg.starts_with('-') {
            first = Some(i);
            break;
        }
        i += 1;
    }
    let words: Vec<&str> = args
        .iter()
        .enumerate()
        .map(|(j, a)| if Some(j) == first { now } else { a.as_str() })
        .collect();
    format!("renamed to mesa {}", words.join(" "))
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
