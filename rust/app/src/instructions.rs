//! `instructions list`: `instructionInventory`, the provider instruction files already on disk:
//! each provider's home (Claude's and Codex's where the environment puts them), the project's
//! folder when one is given, and Antigravity's plugins. A name outside printable ASCII, whose
//! order is ICU's, goes to the original.

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::collate::locale_cmp;
use crate::dispatch::Call;
use crate::output::say_data;

const ALL: &[&str] = &["claude", "codex", "antigravity"];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let project = match call.values.value("project") {
        None => None,
        Some(name) => {
            if let Err(code) = crate::projects::opened(call, name)? {
                return Some(code);
            }
            let file = crate::profile::path(call, "registry")?;
            let registry = crate::projects::registry(Path::new(&file))?;
            let entry = registry.iter().find(|e| e["name"] == name)?;
            Some(PathBuf::from(entry["path"].as_str()?))
        }
    };
    let home = PathBuf::from(std::env::var("HOME").ok().filter(|h| !h.is_empty())?);
    let rows = inventory(&home, project.as_deref())?;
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
        crate::columns::columns(&rows).join("\n")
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

/// The `.md` files in `folder`, linked ones too; none when it does not open. `None` for a name
/// that is not UTF-8.
fn files(folder: &Path) -> Option<Vec<PathBuf>> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Some(Vec::new());
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        let kind = entry.file_type().ok()?;
        if name.ends_with(".md") && (kind.is_file() || kind.is_symlink()) {
            found.push(folder.join(name));
        }
    }
    Some(found)
}

fn inventory(home: &Path, project: Option<&Path>) -> Option<Vec<Value>> {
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
    claude_files.extend(files(&claude.join("rules"))?);
    add(claude_files, "global", &["claude"]);
    let mut agy = Vec::new();
    for folder in [&gemini, &config] {
        agy.push(folder.join("AGENTS.md"));
        agy.push(folder.join("GEMINI.md"));
    }
    for rules in [config.join("rules"), cli.join("rules")] {
        agy.extend(files(&rules)?);
    }
    add(agy, "global", &["antigravity"]);
    if let Some(dir) = project {
        let claude_dir = dir.join(".claude");
        add(vec![dir.join("AGENTS.md")], "project", ALL);
        let mut own = vec![dir.join("CLAUDE.md"), claude_dir.join("CLAUDE.md")];
        own.extend(files(&claude_dir.join("rules"))?);
        add(own, "project", &["claude"]);
        let mut agy = vec![
            dir.join("GEMINI.md"),
            dir.join(".agents/AGENTS.md"),
            dir.join(".agents/GEMINI.md"),
        ];
        for rules in [".agents/rules", ".agent/rules"] {
            agy.extend(files(&dir.join(rules))?);
        }
        add(agy, "project", &["antigravity"]);
    }
    if let Ok(plugins) = fs::read_dir(cli.join("plugins")) {
        for plugin in plugins {
            let plugin = plugin.ok()?;
            if plugin.file_type().ok()?.is_dir() {
                add(
                    files(&plugin.path().join("rules"))?,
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
        let text = path.to_str()?;
        let writable = scope != "plugin" && meta.is_file();
        let mut row = json!({
            "id": text,
            "name": path.file_name()?.to_str()?,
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
    // Array.prototype.sort is stable; an order ICU decides beyond ASCII goes to the original.
    let mut failed = false;
    rows.sort_by(|a, b| {
        let key = |r: &Value, k: &str| r[k].as_str().unwrap_or_default().to_string();
        let by = |k: &str| locale_cmp(&key(a, k), &key(b, k));
        match (by("scope"), by("name")) {
            (Some(Ordering::Equal), Some(name)) => name,
            (Some(scope), Some(_)) => scope,
            _ => {
                failed = true;
                Ordering::Equal
            }
        }
    });
    (!failed).then_some(rows)
}
