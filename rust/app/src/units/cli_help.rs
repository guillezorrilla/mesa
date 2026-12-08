//! Glue from the front door to `cli-help`: `--version`, the command list, an unknown command and
//! any command's `--help`, as `dispatch` in packages/cli/src/cli.ts answers them before a command
//! runs. Everything else, and any argv this parser is unsure of, goes to the original.

use std::ffi::OsString;
use std::process::ExitCode;

use clap::ArgMatches;
use cli_help::port;

use crate::args;
use crate::output::{json_requested, say, usage_error};
use crate::table::{table, takes_string};

pub fn run(_command: &str, _matches: &ArgMatches) -> ExitCode {
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    answer(&argv).unwrap_or_else(|| crate::original::run(&argv))
}

fn answer(argv: &[OsString]) -> Option<ExitCode> {
    let args: Vec<String> = argv
        .iter()
        .map(|a| a.to_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    let table = table();
    let global = |name: &str| takes_string(Some(&table.globals), name);
    // A first, loose pass finds the command wherever the global flags sit.
    let words = args::parse(&args, &global, false)?.positionals;
    if words.first().is_some_and(|w| table.renamed.contains_key(w)) {
        return None;
    }
    let command = table.find(&words);
    let flags = command.and_then(|c| c.get("flags"));
    let values = args::parse(
        &args,
        &|name| global(name).or_else(|| takes_string(flags, name)),
        true,
    )?;
    let json = json_requested(&args);
    if values.given("version") {
        return Some(say(json, &table.version));
    }
    if words.is_empty() {
        let text = port::main_help(table.commands.clone(), table.globals.clone()).ok()?;
        return Some(say(json, &text));
    }
    let Some(command) = command else {
        let message = port::group_usage(words[0].clone(), table.commands.clone()).ok()?;
        return Some(usage_error(json, &message));
    };
    if values.given("help") {
        let text = port::command_help(
            command.clone(),
            table.commands.clone(),
            table.globals.clone(),
        )
        .ok()?;
        return Some(say(json, &text));
    }
    None
}
