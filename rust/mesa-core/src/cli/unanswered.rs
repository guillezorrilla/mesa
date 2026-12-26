//! A call no unit answers (ADR-0035): an error in core's words, never a hand-off to Node.

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

use crate::cli::output::{fail, json_requested};
use crate::cli::table::{table, takes_string};

/// A file that takes one line per unanswered call, for the app cases.
const FALLBACK_LOG: &str = "RUST_ANYTHING_FALLBACK_LOG";

fn log() -> Option<std::fs::File> {
    let path = std::env::var_os(FALLBACK_LOG)?;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()
}

/// Makes the log file, so a run that left nothing unanswered still says it counted.
pub fn report() {
    let _ = log();
}

/// `mesa <args>` that no unit answered.
pub fn run(argv: &[OsString]) -> ExitCode {
    let args: Vec<String> = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let json = json_requested(&args);
    let name = command_name(&args);
    if let Some(mut file) = log() {
        let _ = writeln!(file, "{}", args.join(" "));
    }
    fail(
        json,
        "internal",
        &format!("mesa: {name} is not available in this build"),
    )
}

/// The command argv names, as the command table has it, else its first word.
fn command_name(args: &[String]) -> String {
    let table = table();
    let global = |name: &str| takes_string(Some(&table.globals), name);
    let words = crate::cli::args::parse(args, &global, false)
        .map(|parsed| parsed.positionals)
        .unwrap_or_default();
    table
        .find(&words)
        .and_then(|command| command.get("name")?.as_str())
        .or(words.first().map(String::as_str))
        .unwrap_or("mesa")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::command_name;

    #[test]
    fn the_command_is_named_as_the_table_names_it() {
        let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let name = |w: &[&str]| command_name(&words(w));
        assert_eq!(
            name(&["--profile", "work", "phone", "serve", "--json"]),
            "phone serve"
        );
        assert_eq!(name(&["send", "s1", "hello"]), "send");
        assert_eq!(name(&["nope", "more"]), "nope");
        assert_eq!(name(&[]), "mesa");
    }
}
