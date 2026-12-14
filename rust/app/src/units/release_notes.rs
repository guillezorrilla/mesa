//! Glue from the front door to `release-notes`: what this Mesa is. `whats-new` reads the
//! CHANGELOG.md this binary carries through the port of `parseChangelog`; `about` and `about
//! licenses` are core's about/about.ts, with the attributions build.rs gathers for a release.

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
            let build = data["build"].as_str().unwrap_or_default();
            let mut lines = vec![format!(
                "Mesa {} (build {build}), MIT license",
                table().version
            )];
            lines.extend(columns(&[
                vec!["Docs", &docs],
                vec!["Support", &support],
                vec!["Releases", &releases],
            ]));
            let count = data["attributions"].as_array().map_or(0, Vec::len);
            let s = if count == 1 { "" } else { "s" };
            lines.push(format!(
                "{count} third-party attribution{s}: mesa about licenses"
            ));
            lines.extend(data["note"].as_str().map(str::to_owned));
            Some(say_data(call.json, &data, &lines.join("\n")))
        }
        "about licenses" => {
            let data = about();
            let all = data["attributions"].as_array()?;
            let field = |a: &'_ Value, k: &str| a[k].as_str().unwrap_or_default().to_owned();
            let rows: Vec<Vec<String>> = all
                .iter()
                .map(|a| vec![field(a, "name"), field(a, "version"), field(a, "license")])
                .collect();
            let rows: Vec<Vec<&str>> = rows
                .iter()
                .map(|r| r.iter().map(String::as_str).collect())
                .collect();
            let lines = columns(&rows);
            let text = if lines.is_empty() {
                data["note"].as_str().unwrap_or_default().to_owned()
            } else {
                lines.join("\n")
            };
            Some(say_data(call.json, &data["attributions"], &text))
        }
        "whats-new" => whats_new(call),
        _ => None,
    }
}

/// `about(version, release)` (about/about.ts): a release (build.sh's MESA_BUILD) carries its build
/// number and the attributions this binary was built with; a development build carries none.
fn about() -> Value {
    let mut data = json!({
        "version": table().version,
        "license": "MIT",
        "links": {
            "docs": format!("{REPOSITORY}#readme"),
            "support": format!("{REPOSITORY}/issues"),
            "releases": format!("{REPOSITORY}/releases"),
        },
    });
    match crate::assets::BUILD {
        Some(build) => {
            data["build"] = json!(build);
            data["attributions"] =
                serde_json::from_str(crate::assets::ATTRIBUTIONS).unwrap_or_default();
        }
        None => {
            data["build"] = json!("dev");
            data["attributions"] = json!([]);
            data["note"] = json!(
                "A development build carries no attributions; node scripts/release/licenses.mjs <file> writes them."
            );
        }
    }
    data
}

/// `changelogNotes` of the CHANGELOG.md this binary carries.
pub fn notes() -> Option<Vec<Value>> {
    port::parse_changelog(crate::assets::CHANGELOG.to_owned()).ok()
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
