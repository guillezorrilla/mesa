//! Saved Cloud Logs views (logs/cloud-service.ts `views`, logs/views.ts): `export` writes them to a
//! YAML file; `import` and `import-metrics` (metrics.ts `metricViews`) merge views into them. A
//! file or merged list that does not pass the schema is the original's to word.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::gcp_config::view_fields;
use crate::output::{fail, say_data};
use crate::schema::*;

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs views export" => export(call),
        "logs views import" => {
            // importViews reads the file before anything opens.
            let file = crate::opened::absolute(call.one("file")?)?;
            let text = match std::fs::read(&file) {
                // readFileSync(file, 'utf8'): bytes that are not UTF-8 read as U+FFFD.
                Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Some(fail(call.json, "not_found", &format!("no file {file}")));
                }
                Err(_) => return None,
            };
            // readYaml: a file that does not parse or pass is refused as core words it.
            let schema = obj(vec![("views", list(obj(view_fields(true))))]);
            let read = match crate::yaml::read(Path::new(&file), &text)? {
                Ok(read) => read,
                Err(failure) => return Some(failure.answer(call.json)),
            };
            let read = match check(&schema, Some(&read)) {
                Ok(read) => read?,
                Err(issues) => return Some(invalid_config(&file, &issues)?.answer(call.json)),
            };
            save(call, read["views"].as_array()?.clone())
        }
        "logs views import-metrics" => {
            let project = call.values.value("project")?;
            let args = [
                "logging",
                "metrics",
                "list",
                "--project",
                project,
                "--format",
                "json(name,filter)",
            ];
            let rows = match crate::gcloud::gcloud(project, &args)?
                .and_then(|out| crate::gcloud::json_list(&out).ok_or(("", String::new(), None))?)
            {
                Ok(rows) => rows,
                Err(("", _, _)) => return None,
                Err(e) => return Some(crate::gcloud::fail(call, e)),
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
                // `String(row.name).slice(0, 60)` in UTF-16 units; a cut through a pair is unsure.
                let units: Vec<u16> = name.encode_utf16().take(60).collect();
                let short = String::from_utf16(&units).ok()?;
                views.push(
                    json!({"name": short, "filter": filter, "projects": [project], "metric": name}),
                );
            }
            save(call, views)
        }
        _ => None,
    }
}

/// `saveViews`: `views` merged into the saved ones (`mergeViews`), through config set.
fn save(call: &Call, views: Vec<Value>) -> Option<ExitCode> {
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let names: Vec<&Value> = views.iter().map(|v| &v["name"]).collect();
    let mut merged: Vec<Value> = config["logs"]["views"]
        .as_array()?
        .iter()
        .filter(|v| !names.contains(&&v["name"]))
        .cloned()
        .collect();
    merged.extend(views.iter().cloned());
    if let Err(code) = crate::config_set::set(call, "logs.views", json!(merged))? {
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
    let given = call.one("file")?;
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let file = crate::opened::absolute(given)?;
    let path = Path::new(&file);
    if !path.parent()?.is_dir() || path.is_dir() {
        return None;
    }
    let views = config["logs"]["views"].as_array()?;
    let text = crate::yaml::write(&json!({"views": views}), None)?;
    crate::state::write_atomic(path, text.as_bytes(), 0o666)?;
    let data = json!({"file": file, "views": views.len()});
    let text = format!("wrote {} views to {file}", views.len());
    Some(say_data(call.json, &data, &text))
}
