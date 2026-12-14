//! A call no unit answers (ADR-0035). `phone serve` runs on the Node CLI the release ships beside
//! this binary, the one command that still does; anything else is an error, never a hand-off.

use std::ffi::OsString;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use crate::output::{fail, json_requested};
use crate::table::{table, takes_string};

/// The Node CLI beside this binary in Mesa.app (scripts/release/build.sh).
const BUNDLED: &str = "mesa-node";
/// The checkout a development build was built from, for its Node CLI build.
const CHECKOUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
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
    if name == "phone serve" {
        return phone_serve(argv, json);
    }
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
    let words = crate::args::parse(args, &global, false)
        .map(|parsed| parsed.positionals)
        .unwrap_or_default();
    table
        .find(&words)
        .and_then(|command| command.get("name")?.as_str())
        .or(words.first().map(String::as_str))
        .unwrap_or("mesa")
        .to_owned()
}

/// Becomes the Node CLI on the same argv: the bundled one, else node on the checkout's build.
fn phone_serve(argv: &[OsString], json: bool) -> ExitCode {
    let me = crate::self_path::me().and_then(|me| me.into_iter().next());
    let bundled = me
        .as_deref()
        .map(|me| PathBuf::from(me).with_file_name(BUNDLED))
        .filter(|path| path.is_file());
    let mut command = match bundled {
        Some(path) => Command::new(path),
        None => {
            let mut node = Command::new("node");
            node.arg(PathBuf::from(CHECKOUT).join("packages/cli/dist/mesa.js"));
            node
        }
    };
    command.args(argv);
    // Node's MesaDeps.self: what the listener sets up (sessions, hooks) runs this binary, not Node.
    if let Some(me) = me {
        command.env("MESA_SELF", me);
    }
    let error = command.exec();
    fail(
        json,
        "internal",
        &format!("mesa: cannot run the Node CLI for phone serve: {error}"),
    )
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
