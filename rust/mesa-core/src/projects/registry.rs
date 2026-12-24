//! The profile's registered projects as core's projects/projects.ts lists them (`listProjects`,
//! sorted by name as projects/sort.ts does): the registry (`registry.yaml`) and each project's
//! `mesa.yaml`. A project with scripts to approve, worktree paths, a check, or a file that does
//! not load is `None`, for the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail};
use crate::profile::config::AGENTS;
use crate::shared::formats::schema::*;

/// registry.ts `HEADER`, the comment atop registry.yaml.
pub const HEADER: &str = "Projects registered with this profile. Managed by mesa register.";

/// `RegistrySchema` in projects/registry.ts: the entries, `[]` with no file.
pub fn registry(file: &Path) -> Option<Vec<Value>> {
    registry_read(file).ok()
}

/// `readRegistry`: the entries, `[]` with no file, or what readYaml throws (Node's read error,
/// its invalid_config).
pub fn registry_read(file: &Path) -> Result<Vec<Value>, Failure> {
    if !file.exists() {
        return Ok(Vec::new());
    }
    let text = crate::shared::state::read_text(file)?;
    parse_registry(file, &crate::shared::formats::yaml::read(file, &text)?)
}

/// `updateRegistry` (changeYaml under `registry.yaml.lock`): `change` on the entries, which are
/// parsed again and written only when it is `Ok`; the outer `Err` is what the lock, the read
/// or the write throws.
pub fn change_registry<R, E>(
    file: &Path,
    change: impl FnOnce(&mut Vec<Value>) -> Result<R, E>,
) -> Result<Result<R, E>, Failure> {
    crate::shared::locked::with_file_lock(file, || {
        let mut entries = registry_read(file)?;
        let changed = change(&mut entries);
        if changed.is_ok() {
            let entries = parse_registry(file, &json!({"projects": entries}))?;
            let text =
                crate::shared::formats::yaml::write(&json!({"projects": entries}), Some(HEADER));
            crate::shared::state::written(file, text.as_bytes(), 0o600)?;
        }
        Ok(changed)
    })?
}

/// `RegistrySchema.parse(input)`: the entries, or its invalid_config.
pub(crate) fn parse_registry(file: &Path, input: &Value) -> Result<Vec<Value>, Failure> {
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
    match check(&obj(vec![("projects", list(entry))]), Some(input)) {
        // A parse that passes has the projects list.
        Ok(parsed) => Ok(parsed
            .and_then(|p| p["projects"].as_array().cloned())
            .unwrap_or_default()),
        Err(issues) => Err(invalid_config(&file.display().to_string(), &issues)),
    }
}

/// `ProjectSchema` in projects/project-file.ts; unless `full`, less the scripts and paths this
/// port's readers leave to the original.
fn project_schema(full: bool) -> S {
    let never = || opt(Matches(|_| false));
    let only_empty = || opt(Only(json!([])));
    // overrides.ts: `relativePath` and `argv`.
    let paths = || {
        let relative = |p: &str| git_path::port::relative_file_path(p.to_owned()).is_ok();
        if full {
            opt(list(Pattern(
                relative,
                "must be a repository-relative path",
            )))
        } else {
            only_empty()
        }
    };
    let argv = || {
        let word = Text {
            trim: false,
            min: 1,
            max: usize::MAX,
        };
        if full {
            opt(Items(Box::new(word), 0, 32))
        } else {
            only_empty()
        }
    };
    let recipe = || {
        opt(Text {
            trim: true,
            min: 1,
            max: usize::MAX,
        })
    };
    let themes = crate::profile::config::TERMINAL_THEMES;
    obj(vec![
        (
            "name",
            refine(
                text(),
                vec![
                    (
                        |n| n.as_str().is_some_and(|n| n.encode_utf16().count() <= 252),
                        "must fit projects/<name>.md: at most 252 ASCII characters",
                        &[],
                    ),
                    (
                        |n| {
                            n.as_str().is_some_and(|n| {
                                n.split('-').all(|p| {
                                    !p.is_empty()
                                        && p.bytes()
                                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                                })
                            })
                        },
                        "must be a slug: lowercase letters, digits, and hyphens",
                        &[],
                    ),
                ],
            ),
        ),
        ("agent", opt(Enum(AGENTS))),
        ("priority", def(num(0.0, 1.0), json!(0.5))),
        (
            "guardrail",
            def(Enum(&["normal", "strict"]), json!("normal")),
        ),
        ("coordinatorAllows", opt(Bool)),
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
                ("sparseDirectories", paths()),
                ("carry", paths()),
                ("setup", argv()),
                ("teardown", argv()),
                ("cleanupAfterDays", opt(int(0.0, 3650.0))),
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
        // Where a file of the project opens (projects/open_file.rs).
        (
            "editor",
            opt(obj(vec![("openIn", opt(Enum(&["mesa", "external"])))])),
        ),
        ("logs", opt(obj(vec![("panel", opt(Bool))]))),
        // Whether its sessions may be shared, or only to the person's own store
        // (sessions/share/seal/sealing.rs).
        (
            "sharing",
            opt(Union(vec![Bool, obj(vec![("store", Enum(&["own"]))])])),
        ),
        // The advisor of its new sessions and what that checks (bots/advisor/link.rs), and the paths
        // one never signs off by itself (bots/advisor/review/forced.rs).
        (
            "advisor",
            opt(obj(vec![
                ("name", opt(text())),
                (
                    "checks",
                    opt(list(Enum(crate::bots::advisor::link::CHECKS))),
                ),
                ("human", opt(list(text()))),
            ])),
        ),
        // A check is a script to approve.
        (
            "check",
            if full {
                opt(Text {
                    trim: true,
                    min: 1,
                    max: usize::MAX,
                })
            } else {
                never()
            },
        ),
    ])
}

/// `restoreProjectFile`: a registered folder's missing `mesa.yaml` written back as the minimal
/// project (its name and the schema's defaults) as writeYaml writes it, never over one, or what
/// createFileAtomic throws: the folder's error, else permission denied.
pub fn restore(dir: &str, name: &str) -> Result<(), Failure> {
    if !Path::new(dir).exists() {
        return Ok(());
    }
    let file = Path::new(dir).join("mesa.yaml");
    let minimal = json!({"name": name, "priority": 0.5, "guardrail": "normal"});
    let text = crate::shared::formats::yaml::write(&minimal, None);
    crate::shared::state::create_atomic(&file, text.as_bytes(), 0o666)
        .map(drop)
        .ok_or_else(|| {
            let e = std::fs::metadata(dir)
                .err()
                .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
            Failure::internal(crate::shared::state::node_error(
                &e,
                "open",
                &file.display().to_string(),
            ))
        })
}

/// Registered project `name`'s mesa.yaml, none when the registry, its entry or the file does not read.
pub fn project_named(call: &Call, name: &str) -> Option<Value> {
    let registry = registry(Path::new(&crate::profile::context::path_of(
        call, "registry",
    )))?;
    let entry = registry.iter().find(|e| e["name"] == name)?;
    project_full(entry["path"].as_str()?).ok()
}

/// `readProjectFile`'s project, scripts and paths included, or what it throws.
pub fn project_full(dir: &str) -> Result<Value, Failure> {
    load(&Path::new(dir).join("mesa.yaml"), true)
}

/// `readProjectFile`: `readYaml(file, ProjectSchema)`, or its not_found for a missing file,
/// Node's read error, or its invalid_config. Unless `full`, scripts and paths are the original's.
/// What the company manages is left out of it (profile/managed/overrides.rs).
pub fn load(file: &Path, full: bool) -> Result<Value, Failure> {
    own(file, full).and_then(crate::profile::managed::overrides::applied)
}

/// `load`, with the overrides the Managed config stands above still in it.
pub fn own(file: &Path, full: bool) -> Result<Value, Failure> {
    if !file.exists() {
        let dir = file.parent().unwrap_or(Path::new("")).display();
        let message = format!("no mesa.yaml in {dir}; add one or run mesa register {dir} --create");
        return Err(Failure::new("not_found", message));
    }
    let text = crate::shared::state::read_text(file)?;
    let input = crate::shared::formats::yaml::read(file, &text)?;
    checked(input, full).map_err(|issues| invalid_config(&file.display().to_string(), &issues))
}

/// `parseWith(ProjectSchema, input, file)`: the project or its invalid_config; `None` for an
/// issue the original words.
pub fn parsed(file: &Path, input: Value, full: bool) -> Option<Result<Value, Failure>> {
    Some(match checked(input, full) {
        Ok(project) => Ok(project),
        Err(issues) => Err(invalid_config(&file.display().to_string(), &issues)),
    })
}

/// `ProjectSchema.safeParse(input)`, the old name of worktrees.carry read as carry
/// (`withCarryRenamed`): the project, or zod's issues.
pub fn checked(mut input: Value, full: bool) -> Result<Value, Vec<Issue>> {
    if let Some(Value::Object(worktrees)) = input.get_mut("worktrees")
        && let Some(old) = worktrees.remove("carryIgnoredDirectories")
        && !worktrees.contains_key("carry")
    {
        worktrees.insert("carry".into(), old);
    }
    check(&project_schema(full), Some(&input)).map(|p| p.unwrap_or(Value::Null))
}

/// `listProjects`: each entry's row, in registry order; `None` when a mesa.yaml does not load.
pub fn rows(registry: &[Value], config: &Value) -> Option<Vec<Value>> {
    rows_read(registry, config).ok()
}

/// `listProjects` with the first mesa.yaml's failure to load as core words it.
pub fn rows_read(registry: &[Value], config: &Value) -> Result<Vec<Value>, Failure> {
    registry
        .iter()
        .map(|entry| {
            // RegistrySchema made every path a string.
            let path = entry["path"].as_str().unwrap_or_default();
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
                let p = load(&Path::new(path).join("mesa.yaml"), false)?;
                let mut overrides = serde_json::Map::new();
                for key in [
                    "worktrees", "git", "terminal", "logs", "advisor", "check", "sharing",
                ] {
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
            if let (Some(row), Value::Object(more)) = (row.as_object_mut(), more) {
                row.extend(more);
            }
            Ok(row)
        })
        .collect()
}

/// `sortProjects` by name: pinned first, then by label as `localeCompare` with base
/// sensitivity orders them (listProjects gives every row a string label).
pub fn by_name(mut rows: Vec<Value>) -> Vec<Value> {
    let key = |row: &Value| row["label"].as_str().unwrap_or_default().to_owned();
    rows.sort_by(|a, b| {
        b["pinned"]
            .as_bool()
            .cmp(&a["pinned"].as_bool())
            .then_with(|| crate::shared::text::collate::locale_cmp_base(&key(a), &key(b)))
    });
    rows
}

/// `sortProjects` (projects/sort.ts) for a sort already checked: pinned first, then by label for
/// name, else by the sort's score, highest first. `sessions` is `store.readable()` for
/// last-session and active-sessions; a start time Date.parse does not read counts for none.
pub fn sorted(
    mut rows: Vec<Value>,
    registry: &[Value],
    sessions: &[serde_json::Map<String, Value>],
    sort: &str,
) -> Vec<Value> {
    if sort == "name" {
        return by_name(rows);
    }
    let mut activity: std::collections::HashMap<String, (i64, i64)> =
        std::collections::HashMap::new();
    for s in sessions {
        let started = s
            .get("startedAt")
            .and_then(Value::as_str)
            .and_then(crate::shared::formats::schema::iso_offset_ms)
            .unwrap_or(0);
        let truthy = |k: &str| {
            s.get(k)
                .is_some_and(crate::shared::formats::js_json::truthy)
        };
        let active = !crate::sessions::start::open::is_over(s)
            && !truthy("archivedAt")
            && !truthy("resumedBy");
        for project in crate::receipts::record_scope::session_projects(s) {
            let value = activity.entry(project).or_insert((0, 0));
            value.0 = value.0.max(started);
            value.1 += i64::from(active);
        }
    }
    let visit = |name: &Value| registry.iter().find(|e| e["name"] == *name);
    let score = |row: &Value| -> i64 {
        let name = &row["name"];
        let active = name.as_str().and_then(|n| activity.get(n));
        match sort {
            "recent" => visit(name)
                .and_then(|e| crate::shared::formats::schema::iso_ms(e["visitedAt"].as_str()?))
                .unwrap_or(0),
            "last-session" => active.map_or(0, |a| a.0),
            "active-sessions" => active.map_or(0, |a| a.1),
            _ => visit(name).and_then(|e| e["visits"].as_i64()).unwrap_or(0),
        }
    };
    rows.sort_by(|a, b| {
        b["pinned"]
            .as_bool()
            .cmp(&a["pinned"].as_bool())
            .then_with(|| score(b).cmp(&score(a)))
    });
    rows
}

/// `ctx.open()` then `findProject(name)`: `Ok` when it is registered, else the config's or the
/// project's not_found as the answer.
pub fn open_project(call: &Call, name: &str) -> Result<(), ExitCode> {
    crate::profile::config::loaded(call)?;
    registered(call, name)
}

/// `mesa unregister` (projects.ts `unregisterProject`): the project's entry taken out of the
/// registry; no receipt, as its record names no kind.
pub fn unregister(call: &Call, name: &str) -> Option<ExitCode> {
    if let Err(code) = open_project(call, name) {
        return Some(code);
    }
    let file = crate::profile::context::path_of(call, "registry");
    let removed = change_registry(Path::new(&file), |entries| {
        let entry = entries.iter().find(|e| e["name"] == name).cloned();
        entries.retain(|e| e["name"] != name);
        entry.ok_or(())
    });
    Some(match removed {
        Err(failure) => failure.answer(call.json),
        Ok(Err(())) => {
            let message = format!("no project named {name}; see mesa projects");
            fail(call.json, "not_found", &message)
        }
        Ok(Ok(entry)) => {
            let text = format!("unregistered {name}");
            crate::receipts::write::recorded(call.json, entry, &text, (Value::Null, None))
        }
    })
}

/// `findProject(name)` alone: `Ok` when the registry has it, else core's not_found as the answer.
pub fn registered(call: &Call, name: &str) -> Result<(), ExitCode> {
    registered_failure(call, name).map_err(|f| f.answer(call.json))
}

/// `registered`'s refusal, for the caller to say.
pub fn registered_failure(call: &Call, name: &str) -> Result<(), Failure> {
    let file = crate::profile::context::path_of(call, "registry");
    let registry = registry_read(Path::new(&file))?;
    if registry.iter().any(|e| e["name"] == name) {
        return Ok(());
    }
    let message = format!("no project named {name}; see mesa projects");
    Err(Failure::new("not_found", message))
}

/// logs/service.ts `projectEntry`: `given`, else the project of the session whose window runs
/// this mesa (`callerOf`), else the one the working folder is in (`projectOf`); its registry
/// entry, or core's usage or not_found.
pub fn logs_entry(call: &Call, given: Option<&str>) -> Result<Value, ExitCode> {
    let registry = registry_read(Path::new(&crate::profile::context::path_of(
        call, "registry",
    )))
    .map_err(|f| f.answer(call.json))?;
    let name = match given {
        Some(name) => Some(name.to_owned()),
        None => caller_project(call).or_else(|| {
            let cwd = std::env::current_dir().unwrap_or_default();
            project_of(&cwd.to_string_lossy(), &registry)
        }),
    };
    let Some(name) = name else {
        let message = "name a project: mesa logs sources <project>";
        return Err(fail(call.json, "usage", message));
    };
    registry
        .into_iter()
        .find(|e| e["name"] == name.as_str())
        .ok_or_else(|| {
            let message = format!("no project named {name}; see mesa projects");
            fail(call.json, "not_found", &message)
        })
}

/// `callerOf(...).session?.project`: the window's session of this profile, read with store.find
/// (a record that does not read counts as none).
fn caller_project(call: &Call) -> Option<String> {
    let id = crate::profile::context::window_id()?;
    let profile = crate::profile::context::current(call);
    let window_profile = std::env::var_os("MESA_PROFILE")
        .map_or_else(|| profile.clone(), |p| p.to_string_lossy().into_owned());
    if window_profile != profile {
        return None;
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let record = crate::sessions::record::store::find(Path::new(&dir), &id)?.ok()??;
    record.get("project")?.as_str().map(str::to_owned)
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
            .iter()
            .map(|r| r["label"].as_str().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(labels, ["z", "a", "A-z", "b"]);
        let labels: Vec<Value> = by_name(vec![
            json!({"label": "\u{c9}cole"}),
            json!({"label": "eclair"}),
        ])
        .iter()
        .map(|r| r["label"].clone())
        .collect();
        assert_eq!(labels, ["eclair", "\u{c9}cole"]);
    }
}
