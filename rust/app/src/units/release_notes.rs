//! Glue from the front door to `release-notes`: what this Mesa is. `whats-new` reads the
//! CHANGELOG.md beside packages/ (as a development build of the CLI does) through the port of
//! `parseChangelog`; `about` and `about licenses` are core's about/about.ts for a development
//! build, which carries no attributions.

use std::process::ExitCode;

use clap::ArgMatches;
use release_notes::port;
use serde_json::{Value, json};

use crate::columns::columns;
use crate::dispatch::{self, Call, Step};
use crate::output::{fail, say_data};
use crate::table::table;

const REPOSITORY: &str = "https://github.com/guillezorrilla/mesa";

pub fn run(_command: &str, _matches: &ArgMatches) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) => answer(&call).unwrap_or_else(|| crate::original::run(&argv)),
        None => crate::original::run(&argv),
    }
}

fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "about" => {
            let data = about();
            let links = &data["links"];
            let link = |key: &str| links[key].as_str().unwrap_or_default().to_owned();
            let (docs, support, releases) = (link("docs"), link("support"), link("releases"));
            let mut lines = vec![format!("Mesa {} (build dev), MIT license", table().version)];
            lines.extend(columns(&[
                vec!["Docs", &docs],
                vec!["Support", &support],
                vec!["Releases", &releases],
            ]));
            lines.push("0 third-party attributions: mesa about licenses".to_owned());
            lines.push(data["note"].as_str().unwrap_or_default().to_owned());
            Some(say_data(call.json, &data, &lines.join("\n")))
        }
        "about licenses" => {
            let data = about();
            let note = data["note"].as_str().unwrap_or_default();
            Some(say_data(call.json, &json!([]), note))
        }
        "whats-new" => whats_new(call),
        _ => None,
    }
}

/// `about(version, undefined)`: a development build's version, links and no attributions.
// shortcut: a development build only; a release's Rust mesa must carry its build number and
// attributions (ADR-0017) before this answers there.
fn about() -> Value {
    json!({
        "version": table().version,
        "license": "MIT",
        "links": {
            "docs": format!("{REPOSITORY}#readme"),
            "support": format!("{REPOSITORY}/issues"),
            "releases": format!("{REPOSITORY}/releases"),
        },
        "build": "dev",
        "attributions": [],
        "note": "A development build carries no attributions; node scripts/release/licenses.mjs <file> writes them.",
    })
}

/// `changelogNotes` of the CHANGELOG.md beside packages/: a changelog that does not read gives no
/// notes. One that is not UTF-8 goes to the original, whose decoder replaces what it cannot read.
pub fn notes() -> Option<Vec<Value>> {
    match std::fs::read(std::path::Path::new(crate::original::ROOT).join("CHANGELOG.md")) {
        Ok(bytes) => port::parse_changelog(String::from_utf8(bytes).ok()?).ok(),
        Err(_) => Some(Vec::new()),
    }
}

/// `whatsNew`: the named version's notes, the running one's by default; `not_found` naming it.
fn whats_new(call: &Call) -> Option<ExitCode> {
    let version = call.one("version").unwrap_or(&table().version).to_owned();
    let notes = notes()?;
    let Some(data) = notes.into_iter().find(|n| n["version"] == version.as_str()) else {
        return Some(fail(
            call.json,
            "not_found",
            &format!("no release notes for {version}"),
        ));
    };
    let groups: Vec<String> = [("added", "New"), ("changed", "Changed"), ("fixed", "Fixed")]
        .iter()
        .filter_map(|(key, label)| {
            let notes = data[*key].as_array().filter(|n| !n.is_empty())?;
            let bullets: Vec<String> = notes
                .iter()
                .map(|n| format!("- {}", n.as_str().unwrap_or_default()))
                .collect();
            Some(format!("{label}\n{}", bullets.join("\n")))
        })
        .collect();
    let heading = format!(
        "What's new in {} ({})",
        data["version"].as_str()?,
        data["date"].as_str()?
    );
    let text = if groups.is_empty() {
        format!("{heading}\n\nNo notes for this version.")
    } else {
        std::iter::once(heading)
            .chain(groups)
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    Some(say_data(call.json, &data, &text))
}
