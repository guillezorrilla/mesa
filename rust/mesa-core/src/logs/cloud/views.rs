//! Saved Cloud Logs views (logs/cloud-service.ts `views`, logs/views.ts): `export` writes them to a
//! YAML file; `import` and `import-metrics` (metrics.ts `metricViews`) merge views into them. A
//! file that does not read or pass the schema is core's invalid_config.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::logs::cloud::config::view_fields;
use crate::shared::formats::schema::*;

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs views export" => export(call),
        "logs views import" => {
            // importViews reads the file before anything opens.
            let file = match crate::shared::state::absolute(call.arg("file")) {
                Ok(file) => file,
                Err(failure) => return Some(failure.answer(call.json)),
            };
            let text = match std::fs::read(&file) {
                // readFileSync(file, 'utf8'): bytes that are not UTF-8 read as U+FFFD.
                Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Some(fail(call.json, "not_found", &format!("no file {file}")));
                }
                Err(e) => {
                    let message = crate::shared::state::node_error(&e, "open", &file);
                    return Some(fail(call.json, "internal", &message));
                }
            };
            // readYaml: a file that does not parse or pass is refused as core words it.
            let schema = obj(vec![("views", list(obj(view_fields(true))))]);
            let read = match crate::shared::formats::yaml::read(Path::new(&file), &text) {
                Ok(read) => read,
                Err(failure) => return Some(failure.answer(call.json)),
            };
            let read = match check(&schema, Some(&read)) {
                Ok(read) => read.unwrap_or_default(),
                Err(issues) => return Some(invalid_config(&file, &issues).answer(call.json)),
            };
            // The schema passed: `views` is a list.
            save(call, read["views"].as_array().cloned().unwrap_or_default())
        }
        // "logs views import-metrics", the last name cli/dispatch.rs routes here.
        _ => {
            // --project is required: the prelude refused the call without it.
            let project = call.values.value("project").unwrap_or_default();
            let args = [
                "logging",
                "metrics",
                "list",
                "--project",
                project,
                "--format",
                "json(name,filter)",
            ];
            let rows = match crate::logs::cloud::gcloud::gcloud(project, &args)
                .and_then(|out| crate::logs::cloud::gcloud::json_list(&out))
            {
                Ok(rows) => rows,
                Err(e) => return Some(crate::logs::cloud::gcloud::fail(call, e)),
            };
            let mut views = Vec::new();
            for row in rows {
                let (Some(name), Some(filter)) = (row["name"].as_str(), row["filter"].as_str())
                else {
                    continue;
                };
                if filter.is_empty() {
                    continue;
                }
                // `String(row.name).slice(0, 60)` in UTF-16 units; a cut through a pair leaves U+FFFD.
                let units: Vec<u16> = name.encode_utf16().take(60).collect();
                let short = String::from_utf16_lossy(&units);
                views.push(
                    json!({"name": short, "filter": filter, "projects": [project], "metric": name}),
                );
            }
            save(call, views)
        }
    }
}

/// `saveViews`: `views` merged into the saved ones (`mergeViews`), through config set.
fn save(call: &Call, views: Vec<Value>) -> Option<ExitCode> {
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let names: Vec<&Value> = views.iter().map(|v| &v["name"]).collect();
    let mut merged: Vec<Value> = config["logs"]["views"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| !names.contains(&&v["name"]))
        .cloned()
        .collect();
    merged.extend(views.iter().cloned());
    if let Err(code) = crate::profile::config_set::set(call, "logs.views", json!(merged)) {
        return Some(code);
    }
    let shown: Vec<&str> = views.iter().filter_map(|v| v["name"].as_str()).collect();
    let text = if shown.is_empty() && call.name == "logs views import-metrics" {
        "no log-based metrics".into()
    } else {
        shown.join("\n")
    };
    Some(say_data(call.json, &json!({"views": views}), &text))
}

fn export(call: &Call) -> Option<ExitCode> {
    let given = call.arg("file");
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let file = match crate::shared::state::absolute(given) {
        Ok(file) => file,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let path = Path::new(&file);
    let views = config["logs"]["views"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let text = crate::shared::formats::yaml::write(&json!({"views": views}), None);
    // writeFileAtomic: a folder that is missing, or a folder at the path, throws.
    if let Err(failure) = crate::shared::state::written(path, text.as_bytes(), 0o666) {
        return Some(failure.answer(call.json));
    }
    let data = json!({"file": file, "views": views.len()});
    let text = format!("wrote {} views to {file}", views.len());
    Some(say_data(call.json, &data, &text))
}
