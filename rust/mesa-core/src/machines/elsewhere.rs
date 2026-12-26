//! `mesa --machine <name> <command>`: the command runs on the machine through `mesa serve`, and this
//! process only shows its answer. It is asked before anything else reads the argv, so no command
//! can run here that was meant for there.

use std::io::Write;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::link::{self, Reply};
use super::store::{self, Machine};
use crate::cli::output::{Failure, json_requested, say_data};
use crate::cli::piped::own_stdin;

const FLAG: &str = "--machine";

/// The answer of a call that names a machine; `None` for one of this computer.
pub fn answer() -> Option<ExitCode> {
    let argv = crate::cli::dispatch::args();
    let json = json_requested(&argv);
    match taken(&argv) {
        Ok(None) => None,
        Ok(Some((name, args))) => {
            Some(run(&name, &args, json).unwrap_or_else(|failure| failure.answer(json)))
        }
        Err(failure) => Some(failure.answer(json)),
    }
}

/// The machine named before any `--`, and the argv without it. One that is named wrongly is refused:
/// the call would run here.
fn taken(argv: &[String]) -> Result<Option<(String, Vec<String>)>, Failure> {
    let mut name = None;
    let mut rest = Vec::new();
    let mut words = argv.iter();
    while let Some(word) = words.next() {
        if word == "--" {
            rest.push(word.clone());
            rest.extend(words.cloned());
            break;
        }
        let given = match word.strip_prefix(FLAG) {
            Some("") => words.next().cloned().unwrap_or_default(),
            Some(value) if value.starts_with('=') => value[1..].to_owned(),
            _ => {
                rest.push(word.clone());
                continue;
            }
        };
        if name.replace(given).is_some() {
            return Err(Failure::usage("name one machine: --machine <name>"));
        }
    }
    match name {
        Some(name) if name.is_empty() || name.starts_with('-') => Err(Failure::usage(
            "--machine needs a name: see mesa machines list",
        )),
        name => Ok(name.map(|name| (name, rest))),
    }
}

fn run(name: &str, args: &[String], json: bool) -> Result<ExitCode, Failure> {
    let machine = store::find(name)?;
    let words: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|w| *w != "--json")
        .collect();
    // Found as the machine finds it, wherever the flags stand.
    let command = crate::cli::dispatch::command_words(args);
    let command: Vec<&str> = command.iter().map(String::as_str).collect();
    match command.as_slice() {
        ["machines", ..] => {
            return Err(Failure::usage(
                "mesa machines is about this Mac: run it without --machine",
            ));
        }
        // The machine does not know that a session asks.
        ["agents", "sign-in", ..] => {
            return Err(Failure::usage(format!(
                "sign in with mesa machines sign-in {name} <agent>"
            )));
        }
        ["agents", "trust", ..] => {
            return Err(Failure::usage(format!(
                "answer with mesa machines setup {name} --trust projects, or ask"
            )));
        }
        ["agents", "welcome", ..] => {
            return Err(Failure::usage(format!(
                "answer them with mesa machines welcome {name} <agent>"
            )));
        }
        // It runs with a token of the machine's.
        ["code", "gh", ..] => {
            return Err(Failure::usage(format!("run gh on {name} itself")));
        }
        ["code", what @ ("sign-in" | "sign-out" | "identity"), ..] => {
            return Err(Failure::usage(format!(
                "this is mesa machines code {name}, with --{}",
                if *what == "identity" {
                    "commit-name"
                } else {
                    what
                }
            )));
        }
        _ => {}
    }
    match words.as_slice() {
        ["serve"] => Ok(crate::shared::process::become_argv(&super::ssh::serve(
            &machine,
        ))),
        ["attach", ..] if !words.contains(&"--app") => attach(&machine, args, json),
        _ => Ok(shown(link::call(&machine, args, own_stdin)?)),
    }
}

fn shown(reply: Reply) -> ExitCode {
    let _ = std::io::stdout().write_all(reply.stdout.as_bytes());
    let _ = std::io::stderr().write_all(reply.stderr.as_bytes());
    ExitCode::from(reply.code)
}

/// A session's terminal: the machine says its tmux arguments, which then run there in an `ssh -tt`.
fn attach(machine: &Machine, args: &[String], json: bool) -> Result<ExitCode, Failure> {
    let print = args.iter().any(|a| a == "--print");
    let mut asked: Vec<String> = args.to_vec();
    if !json {
        asked.insert(0, "--json".to_owned());
    }
    if !print {
        asked.insert(0, "--print".to_owned());
    }
    // The flags first: they never follow a `--`.
    let at = asked.iter().position(|a| a == "attach").unwrap_or_default();
    let command = asked.remove(at);
    asked.insert(0, command);
    let reply = link::call(machine, &asked, String::new)?;
    let envelope: Value = serde_json::from_str(&reply.stdout).unwrap_or(Value::Null);
    if envelope["ok"] != true {
        if json {
            return Ok(shown(reply));
        }
        let message = envelope["error"]["message"].as_str();
        eprintln!("{}", message.unwrap_or(reply.stderr.trim()));
        return Ok(ExitCode::from(reply.code.max(1)));
    }
    let argv: Option<Vec<String>> = envelope["data"]["argv"].as_array().and_then(|words| {
        words
            .iter()
            .map(|w| w.as_str().map(str::to_owned))
            .collect()
    });
    let Some(argv) = argv.filter(|argv| !argv.is_empty()) else {
        return Err(Failure::internal(format!(
            "{} gave no terminal to open",
            machine.name
        )));
    };
    let argv = super::ssh::terminal(machine, &argv);
    if !print {
        return Ok(crate::shared::process::become_argv(&argv));
    }
    let data = json!({"target": envelope["data"]["target"], "argv": argv});
    Ok(say_data(json, &data, &argv.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::taken;

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn the_machine_is_found_wherever_a_flag_may_stand_and_never_in_a_goal() {
        let of = |line: &str| taken(&words(line)).ok().flatten();
        let there = Some(("tide".to_owned(), words("--json sessions")));
        assert_eq!(of("--machine tide --json sessions"), there);
        assert_eq!(of("--json --machine=tide sessions"), there);
        assert_eq!(of("--json sessions --machine tide"), there);
        assert_eq!(of("send ab12cd34 -- --machine tide"), None);
        for wrong in [
            "--machine",
            "sessions --machine=",
            "--machine a --machine b sessions",
        ] {
            assert!(taken(&words(wrong)).is_err(), "{wrong}");
        }
    }
}
