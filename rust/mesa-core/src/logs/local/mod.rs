//! The local side of the Logs panel (logs/service.ts `logsService`): the commands over a project's
//! log sources (sources.rs), its log files (files.rs) and its modules.

pub mod entries;
pub mod files;
pub mod read;
pub mod sources;

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::logs::local::files::{change_log_files, file, strings, suggested, tee_argv};
use crate::logs::local::sources::sources;

const MODULE_FILES: [&str; 4] = [
    "build.gradle",
    "build.gradle.kts",
    "pom.xml",
    "package.json",
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let flag = call.values.value("project");
    macro_rules! entry {
        ($given:expr) => {
            match crate::projects::registry::logs_entry(call, $given) {
                Ok(entry) => entry,
                Err(code) => return Some(code),
            }
        };
    }
    match call.name.as_str() {
        "logs modules" => {
            let entry = entry!(call.one("project"));
            // A registry entry's path is a string (registry.rs).
            let modules = match project_modules(entry["path"].as_str().unwrap_or_default()) {
                Ok(modules) => modules,
                Err(failure) => return Some(failure.answer(json)),
            };
            let text = if modules.is_empty() {
                "no modules".into()
            } else {
                modules.join("\n")
            };
            Some(say_data(json, &json!({"modules": modules}), &text))
        }
        "logs file" => {
            let entry = entry!(flag);
            let (path, made) = match file(
                call,
                &entry,
                call.arg("name"),
                !call.values.given("path-only"),
            ) {
                Ok(made) => made,
                Err(code) => return Some(code),
            };
            Some(say_data(json, &made, &path))
        }
        "logs run" => {
            let command = call.rest("command");
            if command.is_empty() {
                return Some(usage_error(json, "name the command to run after --"));
            }
            let entry = entry!(flag);
            let (path, mut made) = match file(call, &entry, call.arg("name"), true) {
                Ok(made) => made,
                Err(code) => return Some(code),
            };
            let argv = tee_argv(&path, command);
            made["exec"] = json!(argv);
            let text = format!("mesa: keeping this output for the Logs panel in {path}");
            let _ = say_data(json, &made, &text);
            exec(&argv)
        }
        "logs files" => {
            let entry = entry!(call.one("project"));
            let files: Vec<String> = strings(&entry["logFiles"]);
            let suggested = suggested(entry["path"].as_str().unwrap_or_default(), &files);
            let mut lines = files.clone();
            lines.extend(
                suggested
                    .iter()
                    .map(|p| format!("{p}  (suggested: mesa logs add {p})")),
            );
            let text = if lines.is_empty() {
                "no log files".into()
            } else {
                lines.join("\n")
            };
            Some(say_data(
                json,
                &json!({"files": files, "suggested": suggested}),
                &text,
            ))
        }
        "logs add" | "logs remove" => {
            let entry = entry!(flag);
            let path = match crate::shared::state::absolute(call.arg("path")) {
                Ok(path) => path,
                Err(failure) => return Some(failure.answer(json)),
            };
            let add = call.name == "logs add";
            if add && !std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
                return Some(fail(json, "not_found", &format!("no file at {path}")));
            }
            let name = entry["name"].as_str().unwrap_or_default();
            let files = match change_log_files(call, name, &path, add) {
                Ok(files) => files,
                Err(failure) => return Some(failure.answer(json)),
            };
            let text = if files.is_empty() && !add {
                "no log files kept".into()
            } else {
                files.join("\n")
            };
            Some(say_data(json, &json!({"files": files}), &text))
        }
        // "logs sources", the last name cli/dispatch.rs routes here.
        _ => {
            let entry = entry!(call.one("project"));
            let sources = match sources(call, &entry) {
                Ok(sources) => sources,
                Err(code) => return Some(code),
            };
            let rows: Vec<Vec<&str>> = sources
                .iter()
                .map(|s| {
                    ["id", "name", "detail"]
                        .iter()
                        .map(|k| s[k].as_str().unwrap_or_default())
                        .collect()
                })
                .collect();
            let text = if rows.is_empty() {
                "no running containers, server sessions or log files for this project".into()
            } else {
                crate::cli::columns::columns(&rows).join("\n")
            };
            Some(say_data(json, &json!({"sources": sources}), &text))
        }
    }
}

/// mesa.ts' `exec`: the process replaced by `/usr/bin/env env <argv>`, which finds it on PATH.
fn exec(argv: &[String]) -> Option<ExitCode> {
    Some(crate::shared::process::become_argv(argv))
}

/// modules.ts `projectModules`: top-level folders with a Gradle, Maven or npm build file.
fn project_modules(dir: &str) -> Result<Vec<String>, crate::cli::output::Failure> {
    let shown = dir;
    let dir = Path::new(dir);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let unlisted = |e: std::io::Error| {
        crate::cli::output::Failure::internal(crate::shared::state::node_error(
            &e, "scandir", shown,
        ))
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(unlisted)? {
        let entry = entry.map_err(unlisted)?;
        // A name that is not UTF-8 reaches node mangled; no module is named so.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if entry.file_type().is_ok_and(|t| t.is_dir())
            && !name.starts_with('.')
            && name != "node_modules"
            && MODULE_FILES
                .iter()
                .any(|b| dir.join(&name).join(b).exists())
        {
            found.push(name);
        }
    }
    found.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Ok(found)
}
