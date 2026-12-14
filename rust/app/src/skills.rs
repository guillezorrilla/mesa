//! `mesa skills list` and `mesa skills sync` (skills/service.ts over library.ts, sync.ts and
//! inventory.ts): Mesa's library (the `skills/` this binary carries, unpacked under ~/.mesa),
//! what the profile and a project enable, the agents' own skill folders, and the links a sync makes.
//! A Codex config.toml toml.rs does not read, frontmatter yaml.rs leaves to the original, or a
//! library that would fail goes to the original.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::opened::absolute;
use crate::output::{fail, say_data};

/// Where Claude Code and Codex look for a project's skills (sync.ts `SKILL_DIRS`).
const SKILL_DIRS: [&str; 2] = [".claude/skills", ".agents/skills"];
/// `GUIDELINES`: the skill `sessions.guidelines` enables.
const GUIDELINES: &str = "agent-guidelines";
const AGENTS: [&str; 3] = ["claude", "codex", "antigravity"];

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "skills list" => list(call),
        "skills sync" => sync(call),
        "skills read" | "skills write" => document(call),
        _ => None,
    }
}

/// A library skill (`LibrarySkill`).
struct Skill {
    name: String,
    description: String,
    path: String,
}

/// The library folder: the skills this binary carries, unpacked as the release's mesa.ts does.
fn library_dir() -> Option<String> {
    crate::assets::skills_dir(&std::env::var("HOME").ok().filter(|h| !h.is_empty())?)
}

/// Whether Mesa's library has `skill` (`requireSkill`); `None` when readLibrary refuses a folder.
pub(crate) fn in_library(skill: &str) -> Option<bool> {
    Some(
        read_library(&library_dir()?)?
            .iter()
            .any(|s| s.name == skill),
    )
}

/// `readLibrary`: each folder's SKILL.md frontmatter, sorted by name; `None` for any folder core
/// would refuse (invalid_config), which the original words.
fn read_library(dir: &str) -> Option<Vec<Skill>> {
    if !Path::new(dir).exists() {
        return Some(Vec::new());
    }
    let mut skills = Vec::new();
    for (name, kind) in entries(dir)? {
        if !kind.is_dir() {
            continue;
        }
        let path = format!("{dir}/{name}");
        let text = fs::read_to_string(format!("{path}/SKILL.md")).ok()?;
        let (skill, description) =
            frontmatter_skill(&crate::vault_list::frontmatter(&text)?, None)?;
        if skill != name {
            return None;
        }
        skills.push(Skill {
            name,
            description,
            path,
        });
    }
    sort_by_locale(&mut skills, |s| &s.name);
    Some(skills)
}

/// `SkillFrontmatterSchema` over a frontmatter (`name` defaulting to `folder`): the name and
/// description, `None` when it does not pass.
fn frontmatter_skill(frontmatter: &Value, folder: Option<&str>) -> Option<(String, String)> {
    let fields = frontmatter.as_object()?;
    let name = match fields.get("name") {
        None | Some(Value::Null) => folder?,
        Some(name) => name.as_str()?,
    };
    let slug = name
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let description = fields.get("description")?.as_str()?;
    (slug && !description.is_empty()).then(|| (name.to_owned(), description.to_owned()))
}

/// readdirSync with its types, in libuv's order (byte order); `None` for a name not UTF-8.
fn entries(dir: &str) -> Option<Vec<(String, fs::FileType)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        found.push((
            entry.file_name().into_string().ok()?,
            entry.file_type().ok()?,
        ));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Some(found)
}

/// `entries` in inventory.ts: none when the folder does not read.
fn entries_or_none(dir: &str) -> Option<Vec<(String, fs::FileType)>> {
    if fs::read_dir(dir).is_err() {
        return Some(Vec::new());
    }
    entries(dir)
}

/// `list.sort((a, b) => key(a).localeCompare(key(b)))`.
fn sort_by_locale<T>(list: &mut [T], key: impl Fn(&T) -> &str) {
    list.sort_by(|a, b| crate::collate::locale_cmp(key(a), key(b)));
}

/// A project's folder (none without one) and the skill names enabled for it.
type Scope = (Option<String>, Vec<String>);

/// `scope`: the project's folder and the enabled names, in their order, deduplicated; `Err`
/// with core's answer (no config, no project, no mesa.yaml).
fn scope(call: &Call, project: Option<&str>) -> Option<Result<Scope, ExitCode>> {
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(Err(code)),
    };
    let mut dir = None;
    let mut extras = Vec::new();
    if let Some(name) = project {
        let registry =
            crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
        let Some(entry) = registry.iter().find(|e| e["name"] == name) else {
            let message = format!("no project named {name}; see mesa projects");
            return Some(Err(fail(call.json, "not_found", &message)));
        };
        let path = entry["path"].as_str()?;
        if absolute(path)? != path {
            return None;
        }
        if !Path::new(path).join("mesa.yaml").exists() {
            let message =
                format!("no mesa.yaml in {path}; add one or run mesa register {path} --create");
            return Some(Err(fail(call.json, "not_found", &message)));
        }
        extras = crate::projects::project_full(path)?.ok()?["skills"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        dir = Some(path.to_owned());
    }
    let guidelines = if config["sessions"]["guidelines"] == true {
        vec![json!(GUIDELINES)]
    } else {
        vec![]
    };
    let mut enabled: Vec<String> = Vec::new();
    for name in config["skills"]
        .as_array()?
        .iter()
        .chain(&guidelines)
        .chain(&extras)
    {
        let name = name.as_str()?.to_owned();
        if !enabled.contains(&name) {
            enabled.push(name);
        }
    }
    Some(Ok((dir, enabled)))
}

/// realpathSync: `None` when it does not resolve.
fn real(path: &str) -> Option<String> {
    fs::canonicalize(path)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
}

/// `inside` (lib/inside.ts): `path`, through its links, is `folder` or under it.
pub(crate) fn inside(path: &str, folder: &str) -> Option<bool> {
    let resolved = |p: &str| {
        if Path::new(p).exists() {
            real(p)
        } else {
            absolute(p)
        }
    };
    let (target, root) = (resolved(path)?, resolved(folder)?);
    Some(target == root || target.starts_with(&format!("{}/", root.trim_end_matches('/'))))
}

/// `isMesaLink`: a symlink resolving inside the library.
fn is_mesa_link(entry: &str, library: &str) -> Option<bool> {
    if !fs::symlink_metadata(entry).is_ok_and(|m| m.file_type().is_symlink()) {
        return Some(false);
    }
    let target = fs::read_link(entry)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()?;
    let parent = Path::new(entry).parent()?.to_str()?;
    let resolved = if target.starts_with('/') {
        absolute(&target)?
    } else {
        absolute(&format!("{parent}/{target}"))?
    };
    inside(&resolved, library)
}

/// `isStaleMesaLink`: an absolute link to `<a skills folder>/<the same name>`, gone, or beside
/// that library's own `mesa` skill.
fn is_stale_mesa_link(entry: &str) -> Option<bool> {
    if !fs::symlink_metadata(entry).is_ok_and(|m| m.file_type().is_symlink()) {
        return Some(false);
    }
    let target = fs::read_link(entry)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()?;
    let name = |p: &str| {
        Path::new(p)
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
    };
    let library = Path::new(&target)
        .parent()
        .and_then(|p| p.to_str())
        .unwrap_or("")
        .to_owned();
    if !target.starts_with('/') || name(&target).is_none() || name(&target) != name(entry) {
        return Some(false);
    }
    if name(&library).as_deref() != Some("skills") {
        return Some(false);
    }
    Some(!Path::new(&target).exists() || Path::new(&library).join("mesa/SKILL.md").exists())
}

/// `skillFolders`: each of the project's skill folders once, an alias of another skipped; `None`
/// when one is there but not a folder (core's readdir would throw).
fn skill_folders(project: &str) -> Option<Vec<(&'static str, String)>> {
    let mut seen = Vec::new();
    let mut folders = Vec::new();
    for dir in SKILL_DIRS {
        let folder = format!("{project}/{dir}");
        if Path::new(&folder).exists() && !Path::new(&folder).is_dir() {
            return None;
        }
        let key = if Path::new(&folder).exists() {
            real(&folder)?
        } else {
            folder.clone()
        };
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        folders.push((dir, folder));
    }
    Some(folders)
}

/// `mesa skills sync <project>`: `syncSkills`, then its result with no receipt (the action has no kind).
fn sync(call: &Call) -> Option<ExitCode> {
    let project = call.one("project")?;
    let library_dir = library_dir()?;
    let (dir, enabled) = match scope(call, Some(project))? {
        Ok(scope) => scope,
        Err(code) => return Some(code),
    };
    let dir = dir?;
    let library = read_library(&library_dir)?;
    let Linked {
        added,
        removed,
        kept,
        conflicts,
        unknown,
    } = link(&library_dir, &library, &enabled, &dir)?;
    let mut lines: Vec<String> = added.iter().map(|l| format!("+ {l}")).collect();
    lines.extend(removed.iter().map(|l| format!("- {l}")));
    lines.extend(
        conflicts
            .iter()
            .map(|l| format!("! {l} (the project's own; left alone)")),
    );
    lines.extend(
        unknown
            .iter()
            .map(|n| format!("? {n} (enabled, but not in Mesa's library)")),
    );
    let text = if lines.is_empty() {
        format!("skills in {project} already in sync")
    } else {
        lines.join("\n")
    };
    let data = json!({"added": added, "removed": removed, "kept": kept, "conflicts": conflicts, "unknown": unknown, "receipt": null});
    Some(say_data(call.json, &data, &text))
}

/// What `syncSkills` did in a folder.
struct Linked {
    added: Vec<String>,
    removed: Vec<String>,
    kept: Vec<String>,
    conflicts: Vec<String>,
    unknown: Vec<String>,
}

/// `syncSkills`: links the enabled library skills into `dir`'s skill folders, unlinks Mesa's
/// others, and keeps the links out of git; `None` when a step fails.
fn link(library_dir: &str, library: &[Skill], enabled: &[String], dir: &str) -> Option<Linked> {
    let mut wanted: Vec<&Skill> = library
        .iter()
        .filter(|s| enabled.contains(&s.name))
        .collect();
    wanted.sort_by(|a, b| a.name.cmp(&b.name));
    let mut unknown: Vec<String> = enabled
        .iter()
        .filter(|n| !library.iter().any(|s| &s.name == *n))
        .cloned()
        .collect();
    // JS sorts by UTF-16 units.
    unknown.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let folders = skill_folders(dir)?;
    let (mut added, mut removed, mut kept, mut conflicts) = (vec![], vec![], vec![], vec![]);
    for (name, folder) in &folders {
        for skill in &wanted {
            let entry = format!("{folder}/{}", skill.name);
            let label = format!("{name}/{}", skill.name);
            if is_mesa_link(&entry, library_dir)? {
                kept.push(label);
            } else if is_stale_mesa_link(&entry)? || fs::symlink_metadata(&entry).is_err() {
                // An earlier library's link goes, so the agent finds this one's skill.
                if fs::symlink_metadata(&entry).is_ok() {
                    fs::remove_file(&entry).ok()?;
                }
                fs::create_dir_all(folder).ok()?;
                std::os::unix::fs::symlink(&skill.path, &entry).ok()?;
                added.push(label);
            } else {
                conflicts.push(label);
            }
        }
        if !Path::new(folder).exists() {
            continue;
        }
        let names: Vec<String> = entries(folder)?.into_iter().map(|(n, _)| n).collect();
        for entry_name in names {
            let entry = format!("{folder}/{entry_name}");
            let mesa = is_mesa_link(&entry, library_dir)? || is_stale_mesa_link(&entry)?;
            if !wanted.iter().any(|s| s.name == entry_name) && mesa {
                fs::remove_file(&entry).ok()?;
                removed.push(format!("{name}/{entry_name}"));
            }
        }
    }
    let links: Vec<String> = added.iter().chain(&kept).cloned().collect();
    crate::exclude::exclude(dir, &links)?;
    Some(Linked {
        added,
        removed,
        kept,
        conflicts,
        unknown,
    })
}

/// `skills.linkInto(project, folder)` as a session's start runs it: Mesa's library and the
/// skills the project enables, read before the session is written.
pub struct Linker {
    library_dir: String,
    library: Vec<Skill>,
    enabled: Vec<String>,
}

/// The project's Linker; `None` for the original to judge.
pub fn linker(call: &Call, project: &str) -> Option<Linker> {
    run_linker(call, Some(project), None)
}

/// `linkInto(project, folder, run)`: the Linker of a Skill run of `run` on `project` (General's
/// with none), with its skill too when it is one of Mesa's pipeline skills.
pub fn run_linker(call: &Call, project: Option<&str>, run: Option<&str>) -> Option<Linker> {
    let library_dir = library_dir()?;
    let (_, mut enabled) = scope(call, project)?.ok()?;
    let pipeline = ["import-notes", "vault-capture", "git-text", "cloud-logs"];
    if let Some(skill) = run.filter(|s| pipeline.contains(s) && !enabled.iter().any(|e| e == s)) {
        enabled.push(skill.to_owned());
    }
    let library = read_library(&library_dir)?;
    Some(Linker {
        library_dir,
        library,
        enabled,
    })
}

impl Linker {
    /// Links them into `folder`; `None` when that fails (the start's warning).
    pub fn link(&self, folder: &str) -> Option<()> {
        link(&self.library_dir, &self.library, &self.enabled, folder).map(|_| ())
    }
}

/// `supportFiles`: every file under a skill folder but its SKILL.md, links skipped, sorted.
fn support_files(folder: &str) -> Option<Vec<String>> {
    let mut files = Vec::new();
    let mut pending = vec![String::new()];
    while !pending.is_empty() {
        let prefix = pending.remove(0);
        let dir = if prefix.is_empty() {
            folder.to_owned()
        } else {
            format!("{folder}/{prefix}")
        };
        for (name, kind) in entries_or_none(&dir)? {
            let path = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if path == "SKILL.md" || kind.is_symlink() {
                continue;
            }
            if kind.is_file() {
                files.push(path);
            } else if kind.is_dir() {
                pending.push(path);
            }
        }
    }
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Some(files)
}

/// An environment variable as `env.X || fallback` reads it; `None` when not UTF-8.
fn env_or(name: &str, fallback: String) -> Option<String> {
    match std::env::var_os(name) {
        Some(v) if !v.is_empty() => v.into_string().ok(),
        _ => Some(fallback),
    }
}

/// One root of skills (inventory.ts `Root`).
struct Root {
    path: String,
    scope: &'static str,
    providers: Vec<&'static str>,
    disabled: bool,
}

/// `nativeRoots`: the agents' own skill folders, a project's first, then plugins'.
fn native_roots(home: &str, claude: &str, project: Option<&str>) -> Option<Vec<Root>> {
    let root = |path: String, scope, providers: &[&'static str]| Root {
        path,
        scope,
        providers: providers.to_vec(),
        disabled: false,
    };
    let mut roots = Vec::new();
    if let Some(p) = project {
        roots.push(root(format!("{p}/.claude/skills"), "project", &["claude"]));
        roots.push(root(
            format!("{p}/.agents/skills"),
            "project",
            &["codex", "antigravity"],
        ));
        roots.push(root(
            format!("{p}/.agent/skills"),
            "project",
            &["antigravity"],
        ));
    }
    roots.push(root(format!("{claude}/skills"), "global", &["claude"]));
    roots.push(root(format!("{home}/.agents/skills"), "global", &["codex"]));
    let plugins = format!("{home}/.gemini/antigravity-cli/plugins");
    roots.push(root(
        format!("{home}/.gemini/antigravity-cli/skills"),
        "global",
        &["antigravity"],
    ));
    for (name, kind) in entries_or_none(&plugins)? {
        if kind.is_dir() {
            roots.push(root(
                format!("{plugins}/{name}/skills"),
                "plugin",
                &["antigravity"],
            ));
        }
    }
    for (_, install, disabled) in installed_plugins(claude, project)? {
        roots.push(Root {
            path: format!("{install}/skills"),
            scope: "plugin",
            providers: vec!["claude"],
            disabled,
        });
    }
    Some(roots)
}

/// `installedPlugins` (agents/claude/plugins.ts): each install's plugin, folder and whether Claude's
/// `enabledPlugins` turns it off.
pub(crate) fn installed_plugins(
    claude: &str,
    project: Option<&str>,
) -> Option<Vec<(String, String, bool)>> {
    let file = format!("{claude}/plugins/installed_plugins.json");
    if !Path::new(&file).exists() {
        return Some(Vec::new());
    }
    let Some(Value::Object(metadata)) = crate::state::read_json(Path::new(&file))? else {
        return Some(Vec::new());
    };
    let Some(Value::Object(plugins)) = metadata.get("plugins") else {
        return Some(Vec::new());
    };
    let enabled = match crate::state::read_json(Path::new(&format!("{claude}/settings.json")))? {
        Some(Value::Object(settings)) => match settings.get("enabledPlugins") {
            Some(Value::Object(e)) => e.clone(),
            Some(Value::Array(_)) => return None,
            _ => Map::new(),
        },
        _ => Map::new(),
    };
    let mut found = Vec::new();
    for (name, installs) in plugins {
        let Some(installs) = installs.as_array() else {
            continue;
        };
        for install in installs {
            let Some(install) = install.as_object() else {
                continue;
            };
            let Some(path) = install.get("installPath").and_then(Value::as_str) else {
                continue;
            };
            let scope = install.get("scope").and_then(Value::as_str);
            let project_path = install.get("projectPath").and_then(Value::as_str);
            let applies = scope == Some("user")
                || (matches!(scope, Some("project" | "local"))
                    && match (project, project_path) {
                        (Some(p), Some(pp)) => absolute(pp)? == absolute(p)?,
                        _ => false,
                    });
            if path.starts_with('/') && applies {
                found.push((
                    name.clone(),
                    path.to_owned(),
                    enabled.get(name) == Some(&json!(false)),
                ));
            }
        }
    }
    Some(found)
}

/// `readSkill(folder, requireName)` after the file was found readable; `Err` when its YAML throws
/// (only yaml.rs's refusal, which the original judges, so `None`).
fn read_skill(folder: &str, require_name: bool) -> Option<Option<(String, String)>> {
    let text = String::from_utf8(fs::read(format!("{folder}/SKILL.md")).ok()?).ok()?;
    let frontmatter = crate::vault_list::frontmatter(&text)?;
    let named = frontmatter.get("name").is_some_and(|n| match n {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        _ => true,
    });
    if require_name && !named {
        return Some(None);
    }
    let base = Path::new(folder).file_name()?.to_str()?;
    Some(frontmatter_skill(&frontmatter, Some(base)))
}

/// `skills read` and `skills write`: the listed skill's SKILL.md or one of its support files,
/// read or saved through the editor (files.rs) in the skill's folder.
fn document(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.values.value("project");
    let rows = match inventory(call, project)? {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    let id = call.one("id")?;
    let file = call.values.value("file").unwrap_or("SKILL.md");
    let Some(row) = rows.iter().find(|r| r["id"] == id) else {
        let message = format!("skill {id} is unavailable");
        return Some(crate::output::fail(json, "not_found", &message));
    };
    let listed = row["supportFiles"]
        .as_array()
        .is_some_and(|f| f.iter().any(|f| f == file));
    if file != "SKILL.md" && !listed {
        let name = row["name"].as_str().unwrap_or_default();
        let message = format!("{file} is not a listed support file of {name}");
        return Some(crate::output::usage_error(json, &message));
    }
    let checkout =
        json!({"project": project.unwrap_or("global"), "path": row["path"], "registered": false});
    if call.name == "skills read" {
        return Some(match crate::files::read(checkout, file, None)? {
            Ok(read) => say_data(json, &read, read["text"].as_str().unwrap_or_default()),
            Err((code, message)) => crate::output::fail(json, code, &message),
        });
    }
    if row["writable"] != true {
        let why = row["readOnlyReason"]
            .as_str()
            .unwrap_or("Skill is read-only");
        return Some(crate::output::usage_error(json, why));
    }
    let text = call.values.value("text").unwrap_or_default();
    let revision = call.values.value("revision").unwrap_or_default();
    let changed = crate::files::change("write", checkout, file, "", text, revision);
    Some(crate::files::changed_answer(
        json,
        changed,
        &format!("saved {file}"),
    ))
}

/// `skills list [project]`: `skillInventory`.
fn list(call: &Call) -> Option<ExitCode> {
    let rows = match inventory(call, call.one("project"))? {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    list_answer(call, rows)
}

/// `skillInventory` for `project`: the library's skills and the providers' own, sorted.
fn inventory(
    call: &Call,
    project: Option<&str>,
) -> Option<Result<Vec<Map<String, Value>>, ExitCode>> {
    let library_dir = library_dir()?;
    let library = read_library(&library_dir)?;
    let (dir, enabled) = match scope(call, project)? {
        Ok(scope) => scope,
        Err(code) => return Some(Err(code)),
    };
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let codex = env_or("CODEX_HOME", format!("{home}/.codex"))?;
    let disabled = codex_disabled(&format!("{codex}/config.toml"))?;
    let claude = env_or("CLAUDE_CONFIG_DIR", format!("{home}/.claude"))?;
    let overrides = match crate::state::read_json(Path::new(&format!("{claude}/settings.json")))? {
        Some(Value::Object(settings)) => match settings.get("skillOverrides") {
            Some(Value::Object(o)) => o.clone(),
            Some(Value::Array(_)) => return None,
            _ => Map::new(),
        },
        _ => Map::new(),
    };
    // listSkills reads the project's skill folders, and fails on one that is not a folder.
    if let Some(dir) = &dir {
        skill_folders(dir)?;
    }
    let mut rows: Vec<Map<String, Value>> = Vec::new();
    for skill in &library {
        let mut row = Map::new();
        row.insert("name".into(), json!(skill.name));
        row.insert("source".into(), json!("mesa"));
        row.insert("enabled".into(), json!(enabled.contains(&skill.name)));
        row.insert("description".into(), json!(skill.description));
        if let Some(dir) = &dir {
            let mut linked = false;
            for d in SKILL_DIRS {
                linked |= is_mesa_link(&format!("{dir}/{d}/{}", skill.name), &library_dir)?;
            }
            row.insert("linked".into(), json!(linked));
        }
        row.insert("id".into(), json!(skill.path));
        row.insert("path".into(), json!(skill.path));
        row.insert("scope".into(), json!("mesa"));
        row.insert("providers".into(), json!(AGENTS));
        row.insert("supportFiles".into(), json!(support_files(&skill.path)?));
        row.insert("writable".into(), json!(false));
        row.insert("readOnlyReason".into(), json!("Mesa ships this skill"));
        row.insert("conflicts".into(), json!([]));
        row.insert("disabledFor".into(), json!([]));
        row.insert("precedence".into(), json!("only-discovered-source"));
        rows.push(row);
    }
    let library_paths: Vec<String> = library.iter().filter_map(|s| real(&s.path)).collect();
    let mut seen: Vec<(String, usize)> = Vec::new();
    for root in native_roots(&home, &claude, dir.as_deref())? {
        for (name, kind) in entries_or_none(&root.path)? {
            if !kind.is_dir() && !kind.is_symlink() {
                continue;
            }
            let path = format!("{}/{name}", root.path);
            let Some(canonical) = real(&path) else {
                continue;
            };
            if !Path::new(&canonical).is_dir() || library_paths.contains(&canonical) {
                continue;
            }
            if let Some((_, at)) = seen.iter().find(|(c, _)| *c == canonical) {
                let row = &mut rows[*at];
                union(row, "providers", &root.providers);
                if root.disabled {
                    union(row, "disabledFor", &root.providers);
                }
                continue;
            }
            let file = format!("{path}/SKILL.md");
            let Ok(skill_file) = fs::symlink_metadata(&file) else {
                continue;
            };
            let linked_file = skill_file.file_type().is_symlink();
            let readable = fs::metadata(&file).is_ok_and(|m| m.is_file());
            let skill = if readable {
                read_skill(&path, root.providers.iter().any(|a| *a != "claude"))?
            } else {
                None
            };
            let invalid = if !readable {
                Some("SKILL.md is not a readable file")
            } else if skill.is_none() {
                Some("SKILL.md has invalid metadata")
            } else {
                None
            };
            let writable = root.scope != "plugin" && !linked_file && readable;
            let mut row = Map::new();
            row.insert("id".into(), json!(path));
            row.insert(
                "name".into(),
                json!(skill.as_ref().map_or(name.as_str(), |s| s.0.as_str())),
            );
            row.insert(
                "description".into(),
                json!(skill.as_ref().map_or("", |s| s.1.as_str())),
            );
            row.insert(
                "source".into(),
                json!(if root.scope == "project" {
                    "repo"
                } else {
                    root.scope
                }),
            );
            row.insert("scope".into(), json!(root.scope));
            row.insert("path".into(), json!(path));
            row.insert("providers".into(), json!(root.providers));
            row.insert("enabled".into(), json!(skill.is_some()));
            if let Some(invalid) = invalid {
                row.insert("invalidReason".into(), json!(invalid));
            }
            row.insert("supportFiles".into(), json!(support_files(&path)?));
            row.insert("writable".into(), json!(writable));
            if !writable {
                let reason = if !readable {
                    "SKILL.md is not a readable file"
                } else if root.scope == "plugin" {
                    "Managed by a provider plugin"
                } else {
                    "Linked SKILL.md"
                };
                row.insert("readOnlyReason".into(), json!(reason));
            }
            row.insert("conflicts".into(), json!([]));
            row.insert(
                "disabledFor".into(),
                json!(if root.disabled {
                    root.providers.clone()
                } else {
                    vec![]
                }),
            );
            row.insert("precedence".into(), json!("only-discovered-source"));
            seen.push((canonical, rows.len()));
            rows.push(row);
        }
    }
    let texts = |row: &Map<String, Value>, key: &str| -> Vec<String> {
        row[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    for at in 0..rows.len() {
        let name = rows[at]["name"].as_str()?.to_owned();
        let providers = texts(&rows[at], "providers");
        let mut off = texts(&rows[at], "disabledFor");
        if providers.iter().any(|p| p == "claude")
            && overrides.get(&name) == Some(&json!("off"))
            && !off.iter().any(|d| d == "claude")
        {
            off.push("claude".into());
        }
        let skill_file = format!("{}/SKILL.md", rows[at]["path"].as_str()?);
        if providers.iter().any(|p| p == "codex")
            && Path::new(&skill_file).exists()
            && disabled.contains(&real(&skill_file)?)
        {
            off.push("codex".into());
        }
        let row = &mut rows[at];
        row["disabledFor"] = json!(off);
        if row["source"] != "mesa" && off.len() == providers.len() {
            row["enabled"] = json!(false);
        }
        let path = rows[at]["path"].as_str()?.to_owned();
        let conflicts: Vec<Value> = rows
            .iter()
            .enumerate()
            .filter(|(i, other)| {
                *i != at
                    && other["name"] == name.as_str()
                    && texts(other, "providers")
                        .iter()
                        .any(|p| providers.contains(p))
                    && other["path"] != path.as_str()
            })
            .map(|(_, other)| other["path"].clone())
            .collect();
        if !conflicts.is_empty() {
            rows[at]["precedence"] = json!("provider-native");
        }
        rows[at]["conflicts"] = json!(conflicts);
    }
    let text_of =
        |row: &Map<String, Value>, key: &str| row[key].as_str().unwrap_or_default().to_owned();
    rows.sort_by(|a, b| {
        let cmp = |k: &str| crate::collate::locale_cmp(&text_of(a, k), &text_of(b, k));
        cmp("name").then_with(|| cmp("path"))
    });
    Some(Ok(rows))
}

/// `skills list`'s answer: the rows, and a table of name, status, providers and path.
fn list_answer(call: &Call, rows: Vec<Map<String, Value>>) -> Option<ExitCode> {
    let text_of =
        |row: &Map<String, Value>, key: &str| row[key].as_str().unwrap_or_default().to_owned();
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|s| {
            let status = if s.contains_key("invalidReason") {
                "invalid"
            } else if s["source"] == "mesa" {
                if s["enabled"] == true {
                    "enabled"
                } else {
                    "off"
                }
            } else if s["enabled"] == true {
                "available"
            } else {
                "disabled"
            };
            vec![
                text_of(s, "name"),
                text_of(s, "scope"),
                status.to_owned(),
                text_of(s, "description"),
            ]
        })
        .collect();
    let text = if rows.is_empty() {
        "no skills; Mesa's library is empty".to_owned()
    } else {
        let refs: Vec<Vec<&str>> = cells
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        crate::columns::columns(&refs).join("\n")
    };
    let data = Value::Array(rows.into_iter().map(Value::Object).collect());
    Some(say_data(call.json, &data, &text))
}

/// `codexDisabledSkills`: the real paths Codex's config.toml turns off (`[[skills.config]]` with
/// `enabled = false` and an absolute `path`); `None` for a file toml.rs leaves to the original.
fn codex_disabled(config: &str) -> Option<Vec<String>> {
    if !Path::new(config).exists() {
        return Some(Vec::new());
    }
    let parsed = crate::toml::parse(&String::from_utf8(fs::read(config).ok()?).ok()?)?;
    let Some(Value::Array(entries)) = parsed.get("skills").and_then(|s| s.get("config")) else {
        return Some(Vec::new());
    };
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry.get("path").and_then(Value::as_str);
        let Some(path) = path.filter(|p| p.starts_with('/')) else {
            continue;
        };
        if entry.get("enabled") == Some(&Value::Bool(false)) {
            let path = absolute(path)?;
            paths.push(if Path::new(&path).exists() {
                real(&path)?
            } else {
                path
            });
        }
    }
    Some(paths)
}

/// `[...new Set([...row[key], ...more])]`.
fn union(row: &mut Map<String, Value>, key: &str, more: &[&str]) {
    let mut list = row[key].as_array().cloned().unwrap_or_default();
    for m in more {
        if !list.contains(&json!(m)) {
            list.push(json!(m));
        }
    }
    row[key] = json!(list);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_skills_pass_as_the_schema_passes_them() {
        let ok = json!({"name": "my-skill", "description": "d", "extra": 1});
        assert_eq!(
            frontmatter_skill(&ok, None),
            Some(("my-skill".into(), "d".into()))
        );
        assert_eq!(
            frontmatter_skill(&json!({"description": "d"}), Some("own")),
            Some(("own".into(), "d".into()))
        );
        for bad in [
            json!({"name": "My", "description": "d"}),
            json!({"name": "-a", "description": "d"}),
            json!({"name": "a", "description": ""}),
            json!({"name": "a"}),
            json!("text"),
        ] {
            assert_eq!(frontmatter_skill(&bad, Some("a")), None, "{bad}");
        }
    }
}
