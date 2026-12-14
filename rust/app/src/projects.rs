//! The profile's registered projects as core's projects/projects.ts lists them (`listProjects`,
//! sorted by name as projects/sort.ts does): the registry (`registry.yaml`) and each project's
//! `mesa.yaml`. A project with scripts to approve, worktree paths, a check, or a file that does
//! not load is `None`, for the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::config::AGENTS;
use crate::dispatch::Call;
use crate::output::{Failure, fail};
use crate::schema::*;

/// `RegistrySchema` in projects/registry.ts: the entries, `[]` with no file.
pub fn registry(file: &Path) -> Option<Vec<Value>> {
    registry_read(file)?.ok()
}

/// `readRegistry`: the entries, `[]` with no file, or readYaml's invalid_config; `None` for an
/// issue the original words.
pub fn registry_read(file: &Path) -> Option<Result<Vec<Value>, Failure>> {
    if !file.exists() {
        return Some(Ok(Vec::new()));
    }
    let hash = || {
        opt(Matches(|h| {
            h.len() == 64
                && h.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }))
    };
    let entry = obj(vec![
        ("name", text()),
        ("path", text()),
        ("label", opt(text())),
        ("pinned", opt(Bool)),
        ("hidden", opt(Bool)),
        ("sessionOrder", opt(list(text()))),
        ("visitedAt", opt(Time)),
        ("visits", opt(int(0.0, 9_007_199_254_740_991.0))),
        (
            "approved",
            opt(obj(vec![
                ("setup", hash()),
                ("teardown", hash()),
                ("check", hash()),
            ])),
        ),
        ("logFiles", opt(list(text()))),
    ]);
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let input = match crate::yaml::read(file, &text)? {
        Ok(input) => input,
        Err(failure) => return Some(Err(failure)),
    };
    Some(
        match check(&obj(vec![("projects", list(entry))]), Some(&input)) {
            Ok(parsed) => Ok(parsed?["projects"].as_array()?.clone()),
            Err(issues) => Err(invalid_config(&file.display().to_string(), &issues)?),
        },
    )
}

/// `ProjectSchema` in projects/project-file.ts, less what this port leaves to the original.
fn project_schema() -> S {
    let never = || opt(Matches(|_| false));
    let only_empty = || opt(Only(json!([])));
    let recipe = || {
        opt(Text {
            trim: true,
            min: 1,
            max: usize::MAX,
        })
    };
    let themes = crate::config::TERMINAL_THEMES;
    obj(vec![
        (
            "name",
            Matches(|n| {
                n.len() <= 252
                    && n.split('-').all(|p| {
                        !p.is_empty()
                            && p.bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                    })
            }),
        ),
        ("agent", opt(Enum(AGENTS))),
        ("priority", def(num(0.0, 1.0), json!(0.5))),
        (
            "guardrail",
            def(Enum(&["normal", "strict"]), json!("normal")),
        ),
        ("tmux", opt(obj(vec![("layout", opt(text()))]))),
        ("skills", opt(list(text()))),
        (
            "worktrees",
            opt(obj(vec![
                (
                    "base",
                    opt(Text {
                        trim: false,
                        min: 1,
                        max: usize::MAX,
                    }),
                ),
                ("fetch", opt(Bool)),
                ("sparseDirectories", only_empty()),
                ("carry", only_empty()),
                ("setup", only_empty()),
                ("teardown", only_empty()),
            ])),
        ),
        (
            "git",
            opt(obj(vec![
                ("commitMessageRecipe", recipe()),
                ("pullRequestRecipe", recipe()),
            ])),
        ),
        ("terminal", opt(obj(vec![("theme", opt(Enum(themes)))]))),
        ("logs", opt(obj(vec![("panel", opt(Bool))]))),
        // A check is a script to approve.
        ("check", never()),
    ])
}

/// `restoreProjectFile`: a registered folder's missing `mesa.yaml` written back as the minimal
/// project (its name and the schema's defaults), never over one. `None` for a name YAML would quote (the original's).
pub fn restore(dir: &str, name: &str) -> Option<()> {
    if !Path::new(dir).exists() {
        return Some(());
    }
    let plain = name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !["true", "false", "null"].contains(&name);
    if !plain {
        return None;
    }
    let file = Path::new(dir).join("mesa.yaml");
    crate::state::create_atomic(
        &file,
        format!("name: {name}\npriority: 0.5\nguardrail: normal\n").as_bytes(),
        0o666,
    )
    .map(|_| ())
}

/// A project's `mesa.yaml` as `load` reads it, `None` when it does not load.
pub fn project(dir: &str) -> Option<Value> {
    load(&Path::new(dir).join("mesa.yaml"))?.ok()
}

/// `readProjectFile` once its file is there: `readYaml(file, ProjectSchema)`, or its
/// invalid_config; `None` for what the original words.
pub fn load(file: &Path) -> Option<Result<Value, Failure>> {
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    match crate::yaml::read(file, &text)? {
        Ok(input) => parsed(file, input),
        Err(failure) => Some(Err(failure)),
    }
}

/// `parseWith(ProjectSchema, input, file)`: the project or its invalid_config; `None` for an
/// issue the original words.
pub fn parsed(file: &Path, input: Value) -> Option<Result<Value, Failure>> {
    Some(match checked(input) {
        Ok(project) => Ok(project),
        Err(issues) => Err(invalid_config(&file.display().to_string(), &issues)?),
    })
}

/// `ProjectSchema.safeParse(input)`, the old name of worktrees.carry read as carry
/// (`withCarryRenamed`): the project, or zod's issues.
pub fn checked(mut input: Value) -> Result<Value, Vec<Issue>> {
    if let Some(Value::Object(worktrees)) = input.get_mut("worktrees")
        && let Some(old) = worktrees.remove("carryIgnoredDirectories")
        && !worktrees.contains_key("carry")
    {
        worktrees.insert("carry".into(), old);
    }
    check(&project_schema(), Some(&input)).map(|p| p.unwrap_or(Value::Null))
}

/// `listProjects`: each entry's row, in registry order; `None` when a mesa.yaml does not load.
pub fn rows(registry: &[Value], config: &Value) -> Option<Vec<Value>> {
    rows_read(registry, config)?.ok()
}

/// `listProjects` with the first mesa.yaml's failure to load as core words it.
pub fn rows_read(registry: &[Value], config: &Value) -> Option<Result<Vec<Value>, Failure>> {
    registry
        .iter()
        .map(|entry| {
            let path = entry["path"].as_str()?;
            let mut row = json!({
                "name": entry["name"],
                "label": entry.get("label").unwrap_or(&entry["name"]),
                "path": path,
                "pinned": entry.get("pinned").unwrap_or(&json!(false)),
                "hidden": entry.get("hidden").unwrap_or(&json!(false)),
                "sessionOrder": entry.get("sessionOrder").unwrap_or(&json!([])),
            });
            let panel = config["logs"]["panel"].clone();
            let more = if !Path::new(path).join("mesa.yaml").exists() {
                json!({"agent": null, "priority": null, "skills": [], "overrides": {}, "terminalTheme": null, "logsPanel": panel, "unapproved": {}, "exists": false})
            } else {
                let p = match load(&Path::new(path).join("mesa.yaml"))? {
                    Ok(p) => p,
                    Err(failure) => return Some(Err(failure)),
                };
                let mut overrides = serde_json::Map::new();
                for key in ["worktrees", "git", "terminal", "logs", "check"] {
                    if let Some(v) = p.get(key) {
                        overrides.insert(key.into(), v.clone());
                    }
                }
                json!({
                    "agent": p.get("agent").unwrap_or(&config["defaultAgent"]),
                    "priority": p["priority"],
                    "skills": p.get("skills").unwrap_or(&json!([])),
                    "overrides": overrides,
                    "terminalTheme": p.pointer("/terminal/theme").unwrap_or(&config["terminal"]["theme"]),
                    "logsPanel": p.pointer("/logs/panel").unwrap_or(&panel),
                    "unapproved": {},
                    "exists": true,
                })
            };
            row.as_object_mut()?.extend(more.as_object()?.clone());
            Some(Ok(row))
        })
        .collect::<Option<Result<Vec<Value>, Failure>>>()
}

/// `sortProjects` by name: pinned first, then by label as `localeCompare` with base
/// sensitivity orders them; `None` for a label that is not a string.
pub fn by_name(mut rows: Vec<Value>) -> Option<Vec<Value>> {
    let key = |row: &Value| row["label"].as_str().unwrap_or_default().to_owned();
    if !rows.iter().all(|r| r["label"].is_string()) {
        return None;
    }
    rows.sort_by(|a, b| {
        b["pinned"]
            .as_bool()
            .cmp(&a["pinned"].as_bool())
            .then_with(|| crate::collate::locale_cmp_base(&key(a), &key(b)))
    });
    Some(rows)
}

/// `ctx.open()` then `findProject(name)`: `Ok` when it is registered, else the config's or the
/// project's not_found as the answer; `None` when the original must judge.
pub fn opened(call: &Call, name: &str) -> Option<Result<(), ExitCode>> {
    if let Err(code) = crate::config::open(call)? {
        return Some(Err(code));
    }
    registered(call, name)
}

/// `findProject(name)` alone: `Ok` when the registry has it, else core's not_found as the answer.
pub fn registered(call: &Call, name: &str) -> Option<Result<(), ExitCode>> {
    let file = crate::profile::path(call, "registry")?;
    let registry = match registry_read(Path::new(&file))? {
        Ok(registry) => registry,
        Err(failure) => return Some(Err(failure.answer(call.json))),
    };
    if registry.iter().any(|e| e["name"] == name) {
        return Some(Ok(()));
    }
    let message = format!("no project named {name}; see mesa projects");
    Some(Err(fail(call.json, "not_found", &message)))
}

/// `runCheck` after `findProject`: a project whose `mesa.yaml` is missing or sets no check is
/// refused before anything runs; one with a check (a script to approve) goes to the original.
pub fn no_check(call: &Call, name: &str) -> Option<ExitCode> {
    let registry = registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let dir = registry.iter().find(|e| e["name"] == name)?["path"].as_str()?;
    let message = if !Path::new(dir).join("mesa.yaml").exists() {
        let message = format!("no mesa.yaml in {dir}; add one or run mesa register {dir} --create");
        return Some(fail(call.json, "not_found", &message));
    } else {
        // project_schema refuses a check, so a file that loads has none.
        if let Err(failure) = load(&Path::new(dir).join("mesa.yaml"))? {
            return Some(failure.answer(call.json));
        }
        format!(
            "project {name} has no check: set one with mesa projects set {name} check \"<command>\""
        )
    };
    Some(fail(call.json, "usage", &message))
}

/// logs/service.ts `projectEntry`: `given`, else the project of the session whose window runs
/// this mesa (`callerOf`), else the one the working folder is in (`projectOf`); its registry
/// entry, or core's usage or not_found.
pub fn logs_entry(call: &Call, given: Option<&str>) -> Option<Result<Value, ExitCode>> {
    let registry = match registry_read(Path::new(&crate::profile::path(call, "registry")?))? {
        Ok(registry) => registry,
        Err(failure) => return Some(Err(failure.answer(call.json))),
    };
    let name = match given {
        Some(name) => Some(name.to_owned()),
        None => match caller_project(call)? {
            Some(project) => Some(project),
            None => project_of(std::env::current_dir().ok()?.to_str()?, &registry),
        },
    };
    let Some(name) = name else {
        let message = "name a project: mesa logs sources <project>";
        return Some(Err(fail(call.json, "usage", message)));
    };
    match registry.into_iter().find(|e| e["name"] == name.as_str()) {
        Some(entry) => Some(Ok(entry)),
        None => {
            let message = format!("no project named {name}; see mesa projects");
            Some(Err(fail(call.json, "not_found", &message)))
        }
    }
}

/// `callerOf(...).session?.project`: the window's session of this profile, read with store.find;
/// `None` when its record does not read.
fn caller_project(call: &Call) -> Option<Option<String>> {
    let Some(id) = crate::profile::window_id() else {
        return Some(None);
    };
    let profile = crate::profile::name(call)?;
    let window_profile = match std::env::var("MESA_PROFILE") {
        Ok(p) => p,
        Err(std::env::VarError::NotPresent) => profile.clone(),
        Err(_) => return None,
    };
    if window_profile != profile {
        return Some(None);
    }
    let dir = crate::profile::path(call, "sessions")?;
    let record = crate::records::find(Path::new(&dir), &id)?.ok()?;
    Some(record.and_then(|r| r.get("project")?.as_str().map(str::to_owned)))
}

/// projects.ts `projectOf`: the registered project `cwd` is in (the innermost), else the one
/// named like its folder.
pub fn project_of(cwd: &str, registry: &[Value]) -> Option<String> {
    let path = |e: &Value| e["path"].as_str().unwrap_or_default().to_owned();
    let inside = registry
        .iter()
        .filter(|e| {
            let p = path(e);
            cwd == p || cwd.starts_with(&format!("{p}/"))
        })
        // sort by path length, longest first; a stable sort keeps the first of equals.
        .fold(None::<&Value>, |best, e| match best {
            Some(b) if path(b).encode_utf16().count() >= path(e).encode_utf16().count() => Some(b),
            _ => Some(e),
        });
    let base = Path::new(cwd)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    inside
        .or_else(|| registry.iter().find(|e| e["name"] == base))
        .and_then(|e| e["name"].as_str().map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_first_then_labels_without_case() {
        let rows = vec![
            json!({"label": "b", "pinned": false}),
            json!({"label": "A-z", "pinned": false}),
            json!({"label": "a", "pinned": false}),
            json!({"label": "z", "pinned": true}),
        ];
        let labels: Vec<String> = by_name(rows)
            .unwrap_or_default()
            .iter()
            .map(|r| r["label"].as_str().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(labels, ["z", "a", "A-z", "b"]);
        let labels: Vec<Value> = by_name(vec![
            json!({"label": "\u{c9}cole"}),
            json!({"label": "eclair"}),
        ])
        .unwrap_or_default()
        .iter()
        .map(|r| r["label"].clone())
        .collect();
        assert_eq!(labels, ["eclair", "\u{c9}cole"]);
        assert!(by_name(vec![json!({"pinned": false})]).is_none());
    }
}
