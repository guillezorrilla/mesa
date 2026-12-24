//! `instructions list`, `read` and `write`: `instructionInventory`, the provider instruction files already on disk:
//! each provider's home (Claude's and Codex's where the environment puts them), the project's
//! folder when one is given, and Antigravity's plugins; one of them read or saved through the
//! editor (projects/files.rs) in its folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::shared::text::collate::locale_cmp;

const ALL: &[&str] = &["claude", "codex", "antigravity"];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let mut project = None;
    if let Some(name) = call.values.value("project") {
        // ctx.open() and findProject: their errors, a registry that does not read among them.
        if let Err(code) = crate::projects::registry::open_project(call, name) {
            return Some(code);
        }
        let file = crate::profile::context::path_of(call, "registry");
        let registry = crate::projects::registry::registry(Path::new(&file)).unwrap_or_default();
        let entry = registry.iter().find(|e| e["name"] == name);
        let dir = entry.and_then(|e| e["path"].as_str()).unwrap_or_default();
        project = Some(PathBuf::from(dir));
    }
    let home = PathBuf::from(crate::profile::context::home());
    let rows = inventory(&home, project.as_deref());
    if call.name != "instructions list" {
        // selected: the listed file, its folder as an unregistered checkout.
        let id = call.arg("id");
        let Some(file) = rows.iter().find(|r| r["id"] == id) else {
            let message = format!("instruction file {id} is unavailable");
            return Some(crate::cli::output::fail(json, "not_found", &message));
        };
        // Every listed row has its path and name.
        let path = Path::new(file["path"].as_str().unwrap_or_default());
        let folder = path.parent().unwrap_or(Path::new("/"));
        let checkout = json!({
            "project": call.values.value("project").unwrap_or("global"),
            "path": folder.to_string_lossy(),
            "registered": false,
        });
        let name = file["name"].as_str().unwrap_or_default();
        if call.name == "instructions read" {
            return Some(match crate::projects::files::read(checkout, name, None) {
                Some(Ok(read)) => say_data(json, &read, read["text"].as_str().unwrap_or_default()),
                Some(Err((code, message))) => crate::cli::output::fail(json, code, &message),
                None => {
                    let message = format!("instruction file {id} could not be read");
                    crate::cli::output::fail(json, "internal", &message)
                }
            });
        }
        if file["writable"] != true {
            let why = file["readOnlyReason"]
                .as_str()
                .unwrap_or("Instruction file is read-only");
            return Some(crate::cli::output::usage_error(json, why));
        }
        let text = call.values.value("text").unwrap_or_default();
        let revision = call.values.value("revision").unwrap_or_default();
        let changed =
            crate::projects::files::change("write", checkout, name, "", text, Some(revision));
        return Some(crate::projects::files::changed_answer(
            json,
            changed,
            &format!("saved {id}"),
        ));
    }
    let text = if rows.is_empty() {
        "no instruction files found".to_string()
    } else {
        let cells: Vec<[String; 4]> = rows
            .iter()
            .map(|r| {
                let providers: Vec<&str> = r["providers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                [
                    r["name"].as_str().unwrap_or_default().to_string(),
                    r["scope"].as_str().unwrap_or_default().to_string(),
                    providers.join(","),
                    r["path"].as_str().unwrap_or_default().to_string(),
                ]
            })
            .collect();
        let rows: Vec<Vec<&str>> = cells
            .iter()
            .map(|c| c.iter().map(String::as_str).collect())
            .collect();
        crate::cli::columns::columns(&rows).join("\n")
    };
    Some(say_data(call.json, &Value::Array(rows), &text))
}

/// An env folder as core reads it: `env.X || fallback`.
fn env_or(name: &str, fallback: PathBuf) -> PathBuf {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or(fallback)
}

/// The `.md` files in `folder`, linked ones too; none when it does not open.
fn files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let kind = entry.file_type().ok();
        if name.to_string_lossy().ends_with(".md")
            && kind.is_some_and(|k| k.is_file() || k.is_symlink())
        {
            found.push(folder.join(name));
        }
    }
    found
}

fn inventory(home: &Path, project: Option<&Path>) -> Vec<Value> {
    let claude = env_or("CLAUDE_CONFIG_DIR", home.join(".claude"));
    let codex = env_or("CODEX_HOME", home.join(".codex"));
    let gemini = home.join(".gemini");
    let (config, cli) = (gemini.join("config"), gemini.join("antigravity-cli"));
    let mut paths: Vec<(PathBuf, &str, &[&str])> = Vec::new();
    let mut add = |list: Vec<PathBuf>, scope: &'static str, providers: &'static [&'static str]| {
        paths.extend(list.into_iter().map(|p| (p, scope, providers)));
    };
    add(
        vec![codex.join("AGENTS.md"), codex.join("AGENTS.override.md")],
        "global",
        &["codex"],
    );
    let mut claude_files = vec![claude.join("CLAUDE.md")];
    claude_files.extend(files(&claude.join("rules")));
    add(claude_files, "global", &["claude"]);
    let mut agy = Vec::new();
    for folder in [&gemini, &config] {
        agy.push(folder.join("AGENTS.md"));
        agy.push(folder.join("GEMINI.md"));
    }
    for rules in [config.join("rules"), cli.join("rules")] {
        agy.extend(files(&rules));
    }
    add(agy, "global", &["antigravity"]);
    if let Some(dir) = project {
        let claude_dir = dir.join(".claude");
        add(vec![dir.join("AGENTS.md")], "project", ALL);
        let mut own = vec![dir.join("CLAUDE.md"), claude_dir.join("CLAUDE.md")];
        own.extend(files(&claude_dir.join("rules")));
        add(own, "project", &["claude"]);
        let mut agy = vec![
            dir.join("GEMINI.md"),
            dir.join(".agents/AGENTS.md"),
            dir.join(".agents/GEMINI.md"),
        ];
        for rules in [".agents/rules", ".agent/rules"] {
            agy.extend(files(&dir.join(rules)));
        }
        add(agy, "project", &["antigravity"]);
    }
    if let Ok(plugins) = fs::read_dir(cli.join("plugins")) {
        for plugin in plugins.flatten() {
            if plugin.file_type().is_ok_and(|k| k.is_dir()) {
                add(
                    files(&plugin.path().join("rules")),
                    "plugin",
                    &["antigravity"],
                );
            }
        }
    }
    let mut rows = Vec::new();
    for (path, scope, providers) in paths {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() && !meta.is_symlink() {
            continue;
        }
        let text = path.to_string_lossy();
        let writable = scope != "plugin" && meta.is_file();
        let mut row = json!({
            "id": text,
            "name": path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(),
            "path": text,
            "scope": scope,
            "providers": providers,
            "writable": writable,
        });
        if !writable {
            let why = if scope == "plugin" {
                "Managed by a provider plugin"
            } else {
                "Linked instruction file"
            };
            row["readOnlyReason"] = json!(why);
        }
        rows.push(row);
    }
    // Array.prototype.sort is stable.
    rows.sort_by(|a, b| {
        let key = |r: &Value, k: &str| r[k].as_str().unwrap_or_default().to_string();
        let by = |k: &str| locale_cmp(&key(a, k), &key(b, k));
        by("scope").then_with(|| by("name"))
    });
    rows
}
