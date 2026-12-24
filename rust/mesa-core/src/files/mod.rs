//! A checkout's files as a person goes through them: a folder's entries with their git status, a
//! file's kind, files copied in, finding one by name or by its text, a table's rows, and what the Mac does with one. Reading and
//! changing one file is projects/files.rs.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

mod find;
mod import;
mod list;
mod mac;
mod marks;
mod parts;
mod preview;
mod search;
pub(crate) mod show;
mod stamp;
mod table;
pub(crate) mod trash;

/// The files opened last in each project, among the `kept` ones.
const RECENT: &str = "recent.json";

/// Where the profile keeps what finding a file and searching write down for themselves.
fn kept(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("files")
}

/// A person opened `path` in `project`: of two files that fit as well, it now comes first.
pub(crate) fn opened(call: &Call, project: &str, path: &str) {
    find::recent::opened(&kept(call).join(RECENT), project, path);
}

pub fn answer(call: &Call) -> ExitCode {
    run(call).unwrap_or_else(|failure| failure.answer(call.json))
}

fn run(call: &Call) -> Result<ExitCode, Failure> {
    let checkout = match crate::git::command::selected_checkout(call, call.arg("project")) {
        Some(Ok(checkout)) => checkout,
        Some(Err(code)) => return Ok(code),
        None => return Err(Failure::internal("the checkout could not be resolved")),
    };
    let root = checkout["path"].as_str().unwrap_or_default().to_owned();
    let path = call.arg("path");
    match call.name.as_str() {
        "files list" => {
            let marks = marks::Marks::read(&root)?;
            let git_dir = crate::git::command::said(&root, &["rev-parse", "--absolute-git-dir"])?;
            let mut data = json!({"checkout": checkout, "gitDir": git_dir});
            let lines = match call.values.value("filter") {
                Some(filter) => {
                    let recents = find::recent::of(&kept(call).join(RECENT), call.arg("project"));
                    let (entries, truncated) = list::matching(&root, &marks, filter, &recents)?;
                    let lines = list::lines(&entries);
                    data["entries"] = json!(entries);
                    data["truncated"] = json!(truncated);
                    lines
                }
                None => {
                    let folders = list::folders(&root, &marks, call.rest("folders"))?;
                    let lines = folders
                        .iter()
                        .filter_map(|f| f["entries"].as_array())
                        .flat_map(|entries| list::lines(entries))
                        .collect();
                    data["folders"] = json!(folders);
                    lines
                }
            };
            let text = match lines.is_empty() {
                true => "no files".to_owned(),
                false => lines.join("\n"),
            };
            Ok(say_data(call.json, &data, &text))
        }
        "files find" => find::find(call, &checkout, &root),
        "files search" => search::search(call, &checkout, &root),
        "files show" => {
            let any_size = call.values.given("any-size");
            let shown = match call.values.value("rev") {
                Some(rev) => show::show_at(&checkout, &root, path, rev, any_size),
                None => {
                    let known = call.values.value("known");
                    show::show(&checkout, &root, path, any_size, known)
                }
            }?;
            let text = format!(
                "{path}: {}, {}, {} bytes",
                shown["kind"].as_str().unwrap_or_default(),
                shown["type"].as_str().unwrap_or_default(),
                shown["size"]
            );
            Ok(say_data(call.json, &shown, &text))
        }
        "files table" => table::table(call, &checkout, path),
        "files preview" => {
            let data = match call.values.value("asset") {
                Some(asset) => preview::asset(&root, path, asset, &call.values.values("allow"))?,
                None => preview::page(&checkout, &root, path)?,
            };
            let named = |folder: &Value| match folder.as_str().unwrap_or_default() {
                "" => "the checkout's top folder".to_owned(),
                folder => format!("{folder}/"),
            };
            let text = match (data.get("asks"), data["type"].as_str()) {
                (Some(folder), _) => format!("{path} has to be allowed {} first", named(folder)),
                (None, Some(mime)) => format!("{}: {mime}", data["path"].as_str().unwrap_or(path)),
                (None, None) => format!("{path} may load what is in {}", named(&data["folder"])),
            };
            Ok(say_data(call.json, &data, &text))
        }
        "files import" => {
            let folder = call.values.value("folder").unwrap_or_default();
            let copied = import::import(&root, folder, call.rest("sources"))?;
            let text = format!("copied in {}", copied.join(", "));
            Ok(recorded(
                call,
                json!({"checkout": checkout, "paths": copied}),
                &text,
            ))
        }
        name => {
            let said = match name {
                "files reveal" => mac::reveal(&root, path).map(|()| "shown in Finder"),
                "files launch" => mac::launch(&root, path).map(|()| "opened"),
                _ => mac::copy(&root, path, call.values.given("image")).map(|()| "copied"),
            }?;
            let data = json!({"checkout": checkout, "path": path});
            Ok(say_data(call.json, &data, &format!("{said}: {path}")))
        }
    }
}

fn recorded(call: &Call, data: Value, text: &str) -> ExitCode {
    crate::receipts::write::recorded(call.json, data, text, (Value::Null, None))
}

/// The real path of `path` in the checkout at `root`, which must be what `want` says.
fn target(root: &str, path: &str, want: crate::projects::files::Want) -> Result<String, Failure> {
    match crate::projects::files::checked(root, path, want) {
        Some(Ok(target)) => Ok(target),
        Some(Err((code, message))) => Err(Failure::new(code, message)),
        None => Err(Failure::new("not_found", format!("{path} is unavailable"))),
    }
}
