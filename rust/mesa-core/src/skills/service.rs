//! `mesa skills list` and `mesa skills sync` (skills/service.ts over library.ts, sync.ts and
//! inventory.ts): Mesa's library (the `skills/` this binary carries, unpacked under ~/.mesa),
//! what the profile and a project enable, the agents' own skill folders, and the links a sync makes.
//! A Codex config.toml shared/formats/toml.rs does not read, frontmatter shared/formats/yaml.rs leaves to the original, or a
//! library that would fail goes to the original.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::record::opened::absolute;
use crate::shared::state::node_error;

/// Where Claude Code and Codex look for a project's skills (sync.ts `SKILL_DIRS`).
const SKILL_DIRS: [&str; 2] = [".claude/skills", ".agents/skills"];
/// `GUIDELINES`: the skill `sessions.guidelines` enables.
const GUIDELINES: &str = "agent-guidelines";
const AGENTS: [&str; 3] = ["claude", "codex", "antigravity"];

/// `mesa skills list` and `mesa skills sync`, the only names that reach here.
pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "skills read" | "skills write" => document(call),
        "skills list" => Some(list(call).unwrap_or_else(|f| f.answer(call.json))),
        "skills set" => Some(set_project(call).unwrap_or_else(|f| f.answer(call.json))),
        _ => Some(sync(call).unwrap_or_else(|f| f.answer(call.json))),
    }
}

/// skills/service.ts `setProject` (`mesa skills set`): a shipped skill added to or removed from a
/// project's mesa.yaml `skills`, refused while the profile turns it on everywhere.
fn set_project(call: &Call) -> Result<ExitCode, Failure> {
    let (project, name) = (call.arg("project"), call.arg("name"));
    let enabled = match call.values.value("enabled").unwrap_or_default() {
        "true" => true,
        "false" => false,
        _ => return Err(Failure::new("usage", "--enabled must be true or false")),
    };
    if !read_library(&library_dir()?)?
        .iter()
        .any(|s| s.name == name)
    {
        return Err(Failure::new("not_found", format!("no Mesa skill {name}")));
    }
    let config = crate::profile::config::opened(call)?;
    let profile = crate::profile::context::current(call);
    let listed = config["skills"]
        .as_array()
        .is_some_and(|s| s.iter().any(|s| s == name));
    if !enabled && listed {
        return Err(Failure::new(
            "usage",
            format!(
                "{name} is on in profile {profile}'s skills, so one project cannot turn it off; change the profile with mesa config set skills"
            ),
        ));
    }
    if !enabled && name == "agent-guidelines" && config["sessions"]["guidelines"] == true {
        return Err(Failure::new(
            "usage",
            format!(
                "{name} is on for every project in profile {profile}; turn it off in Settings or with mesa config set sessions.guidelines false"
            ),
        ));
    }
    crate::projects::registry::registered_failure(call, project)?;
    let registry = crate::profile::context::path_of(call, "registry");
    let dir = crate::projects::registry::registry(Path::new(&registry))
        .unwrap_or_default()
        .into_iter()
        .find(|e| e["name"] == project)
        .and_then(|e| e["path"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let file = Path::new(&dir).join("mesa.yaml");
    let current: Vec<Value> = crate::projects::registry::load(&file, true)?["skills"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let has = current.iter().any(|s| s == name);
    let result = |skills: &[Value], changed: bool| json!({"project": project, "name": name, "enabled": enabled, "skills": skills, "changed": changed});
    if has == enabled {
        let state = if enabled { "enabled" } else { "disabled" };
        let text = format!("{name} already {state} in {project} mesa.yaml");
        let data = result(&current, false);
        return Ok(crate::receipts::write::recorded(
            call.json,
            data,
            &text,
            (Value::Null, None),
        ));
    }
    let skills: Vec<Value> = if enabled {
        current.iter().cloned().chain([json!(name)]).collect()
    } else {
        current.iter().filter(|s| *s != name).cloned().collect()
    };
    crate::projects::set::set(
        &file,
        &["skills".to_owned()],
        Some(&Value::Array(skills.clone())),
    )?;
    let data = result(&skills, true);
    // ctx.record with no kind keeps no receipt.
    let kept = (Value::Null, None);
    let text = format!("updated {name} in {project} mesa.yaml; run mesa skills sync {project}");
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, kept,
    ))
}

/// A library skill (`LibrarySkill`).
#[derive(Clone)]
struct Skill {
    name: String,
    description: String,
    path: String,
}

/// The library folder: the skills this binary carries, unpacked as the release's mesa.ts does.
fn library_dir() -> Result<String, Failure> {
    let home = crate::profile::context::home();
    crate::shared::assets::skills_dir(&home).ok_or_else(|| {
        Failure::internal(format!(
            "{home}/.mesa/.skills: Mesa's skills could not be unpacked"
        ))
    })
}

/// `isMesaLink` of `entry` against Mesa's library; false when the library does not unpack.
pub(crate) fn mesa_link(entry: &str) -> bool {
    library_dir().is_ok_and(|library| is_mesa_link(entry, &library))
}

/// The names of the Skills Mesa ships.
pub(crate) fn shipped() -> Result<Vec<String>, Failure> {
    let library = read_library(&library_dir()?)?;
    Ok(library.into_iter().map(|s| s.name).collect())
}

/// The company Skills that are on in this profile (library/place.rs), each by its link there, so a
/// new version reaches every project at once; none when the profile joined no library.
fn company(call: &Call) -> Vec<Skill> {
    let place = crate::library::place::Place::here(call);
    if !matches!(crate::library::company::in_use(&place), Ok(Some(_))) {
        return Vec::new();
    }
    let dir = place.skills().display().to_string();
    let names = entries_or_none(&dir).into_iter().map(|(name, _)| name);
    names
        .filter_map(|name| {
            let path = format!("{dir}/{name}");
            let (_, description) = read_skill(&path, true)?;
            Some(Skill {
                name,
                description,
                path,
            })
        })
        .collect()
}

/// Whether `entry` is a link into a company library of a profile of this Mac, there still or not.
fn is_company_link(entry: &str) -> bool {
    let Ok(target) = fs::read_link(entry) else {
        return false;
    };
    let profiles = format!("{}/.mesa/", crate::profile::context::home());
    let target = target.to_string_lossy();
    let inside = target.strip_prefix(&profiles).unwrap_or_default();
    matches!(inside.split('/').collect::<Vec<_>>()[..], [_, "library", "skills", name] if entry.ends_with(&format!("/{name}")))
}

/// Takes the links into `skills`, the folder of a company library, out of every project of this profile,
/// its worktrees and General's runs; the ones that could not be removed.
pub(crate) fn unlink(call: &Call, skills: &Path) -> Vec<String> {
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry(Path::new(&registry)).unwrap_or_default();
    let roots = registry
        .iter()
        .filter_map(|e| absolute(e["path"].as_str()?));
    let folders = roots.flat_map(|root| {
        let trees = crate::git::command::worktrees(&root).unwrap_or_default();
        let trees = trees.into_iter().map(|(path, _)| path);
        std::iter::once(root).chain(trees).collect::<Vec<_>>()
    });
    let general = crate::profile::context::path_of(call, "generalRuns");
    let mut kept = Vec::new();
    for folder in folders.chain([general]) {
        for dir in SKILL_DIRS {
            let dir = format!("{folder}/{dir}");
            for (name, _) in entries_or_none(&dir) {
                let entry = format!("{dir}/{name}");
                let ours = fs::read_link(&entry).is_ok_and(|to| to == skills.join(&name));
                if ours && fs::remove_file(&entry).is_err() {
                    kept.push(entry);
                }
            }
        }
    }
    kept
}

/// Whether Mesa's library has `skill` (`requireSkill`); `None` when readLibrary refuses a folder.
pub(crate) fn in_library(skill: &str) -> Option<bool> {
    let library = read_library(&library_dir().ok()?).ok()?;
    Some(library.iter().any(|s| s.name == skill))
}

/// Whether a bot here can have `skill`: Mesa's library has it, or the company's, on in this profile.
pub(crate) fn usable(call: &Call, skill: &str) -> bool {
    in_library(skill) == Some(true) || company(call).iter().any(|s| s.name == skill)
}

/// `readLibrary`: each folder's SKILL.md frontmatter, sorted by name; core's invalid_config for a
/// folder whose SKILL.md is missing, does not read, or names another skill.
fn read_library(dir: &str) -> Result<Vec<Skill>, Failure> {
    if !Path::new(dir).exists() {
        return Ok(Vec::new());
    }
    let mut skills = Vec::new();
    let found = entries(dir).map_err(|e| Failure::internal(node_error(&e, "scandir", dir)))?;
    for (name, kind) in found {
        if !kind.is_dir() {
            continue;
        }
        let path = format!("{dir}/{name}");
        let file = format!("{path}/SKILL.md");
        let text = if Path::new(&file).exists() {
            crate::shared::state::read_text(Path::new(&file))?
        } else {
            String::new()
        };
        let invalid = || {
            let message = format!("{file}: needs a name and a description in its frontmatter");
            Failure::new("invalid_config", message)
        };
        let frontmatter = crate::vault::reading::note::frontmatter(&text).ok_or_else(invalid)?;
        let (skill, description) = frontmatter_skill(&frontmatter, None).ok_or_else(invalid)?;
        if skill != name {
            let message = format!("{file}: name is {skill}, not {name}");
            return Err(Failure::new("invalid_config", message));
        }
        skills.push(Skill {
            name,
            description,
            path,
        });
    }
    sort_by_locale(&mut skills, |s| &s.name);
    Ok(skills)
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

/// readdirSync with its types, in libuv's order (byte order); a name not UTF-8 as Node decodes it.
fn entries(dir: &str) -> std::io::Result<Vec<(String, fs::FileType)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        found.push((name, entry.file_type()?));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

/// `entries` in inventory.ts: none when the folder does not read.
fn entries_or_none(dir: &str) -> Vec<(String, fs::FileType)> {
    entries(dir).unwrap_or_default()
}

/// `list.sort((a, b) => key(a).localeCompare(key(b)))`.
fn sort_by_locale<T>(list: &mut [T], key: impl Fn(&T) -> &str) {
    list.sort_by(|a, b| crate::shared::text::collate::locale_cmp(key(a), key(b)));
}

/// A project's folder (none without one) and the skill names enabled for it.
type Scope = (Option<String>, Vec<String>);

/// `scope`: the project's folder and the enabled names, in their order, deduplicated; `Err`
/// with core's answer (no config, no project, no mesa.yaml).
fn scope(call: &Call, project: Option<&str>) -> Result<Scope, Failure> {
    let file = crate::profile::context::path_of(call, "config");
    let Some(config) = crate::profile::config::read(Path::new(&file))? else {
        let message = crate::profile::config::not_found(Path::new(&file));
        return Err(Failure::new("not_found", message));
    };
    let mut dir = None;
    let mut extras = Vec::new();
    if let Some(name) = project {
        let registry = crate::profile::context::path_of(call, "registry");
        let registry = crate::projects::registry::registry_read(Path::new(&registry))?;
        let Some(entry) = registry.iter().find(|e| e["name"] == name) else {
            let message = format!("no project named {name}; see mesa projects");
            return Err(Failure::new("not_found", message));
        };
        // projectDir resolves the registered path.
        let registered = entry["path"].as_str().unwrap_or_default();
        let path = absolute(registered).unwrap_or_else(|| registered.to_owned());
        if !Path::new(&path).join("mesa.yaml").exists() {
            let message =
                format!("no mesa.yaml in {path}; add one or run mesa register {path} --create");
            return Err(Failure::new("not_found", message));
        }
        let own = crate::projects::registry::project_full(&path)?;
        extras = own["skills"].as_array().cloned().unwrap_or_default();
        dir = Some(path);
    }
    let guidelines = if config["sessions"]["guidelines"] == true {
        vec![json!(GUIDELINES)]
    } else {
        vec![]
    };
    let mut enabled: Vec<String> = Vec::new();
    // The schemas make each a list of names.
    let listed = config["skills"].as_array().into_iter().flatten();
    for name in listed.chain(&guidelines).chain(&extras) {
        let Some(name) = name.as_str().map(str::to_owned) else {
            continue;
        };
        if !enabled.contains(&name) {
            enabled.push(name);
        }
    }
    Ok((dir, enabled))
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

/// `isMesaLink`: a symlink resolving inside the library (a link that does not read is not one).
fn is_mesa_link(entry: &str, library: &str) -> bool {
    if !fs::symlink_metadata(entry).is_ok_and(|m| m.file_type().is_symlink()) {
        return false;
    }
    let Ok(target) = fs::read_link(entry) else {
        return false;
    };
    let target = target.to_string_lossy();
    let parent = Path::new(entry).parent().map(|p| p.to_string_lossy());
    let joined = match parent {
        Some(parent) if !target.starts_with('/') => format!("{parent}/{target}"),
        _ => target.into_owned(),
    };
    absolute(&joined).and_then(|resolved| inside(&resolved, library)) == Some(true)
}

/// `isStaleMesaLink`: an absolute link to `<a skills folder>/<the same name>`, gone, or beside
/// that library's own `mesa` skill.
fn is_stale_mesa_link(entry: &str) -> bool {
    if !fs::symlink_metadata(entry).is_ok_and(|m| m.file_type().is_symlink()) {
        return false;
    }
    let Ok(target) = fs::read_link(entry) else {
        return false;
    };
    let target = target.to_string_lossy().into_owned();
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
        return false;
    }
    if name(&library).as_deref() != Some("skills") {
        return false;
    }
    !Path::new(&target).exists() || Path::new(&library).join("mesa/SKILL.md").exists()
}

/// `skillFolders`: each of the project's skill folders once, an alias of another skipped; the
/// error readdir throws for one there that is not a folder.
fn skill_folders(project: &str) -> Result<Vec<(&'static str, String)>, Failure> {
    let mut seen = Vec::new();
    let mut folders = Vec::new();
    for dir in SKILL_DIRS {
        let folder = format!("{project}/{dir}");
        let key = if Path::new(&folder).exists() {
            let failed = |e: std::io::Error, call| Failure::internal(node_error(&e, call, &folder));
            fs::read_dir(&folder).map_err(|e| failed(e, "scandir"))?;
            fs::canonicalize(&folder)
                .map_err(|e| failed(e, "realpath"))?
                .to_string_lossy()
                .into_owned()
        } else {
            folder.clone()
        };
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        folders.push((dir, folder));
    }
    Ok(folders)
}

/// `mesa skills sync <project>`: `syncSkills`, then its result with no receipt (the action has no kind).
fn sync(call: &Call) -> Result<ExitCode, Failure> {
    let project = call.arg("project");
    let library_dir = library_dir()?;
    let (dir, enabled) = scope(call, Some(project))?;
    // INFALLIBLE: scope of a project gives its folder.
    let dir = dir.expect("a project's scope has its folder");
    let library = read_library(&library_dir)?;
    let Linked {
        added,
        removed,
        kept,
        conflicts,
        unknown,
    } = link(&library_dir, &library, &enabled, &company(call), &dir)?;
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
    Ok(say_data(call.json, &data, &text))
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
/// others, and keeps the links out of git; the error of a step that fails.
fn link(
    library_dir: &str,
    library: &[Skill],
    enabled: &[String],
    company: &[Skill],
    dir: &str,
) -> Result<Linked, Failure> {
    let failed =
        |e: std::io::Error, call: &str, path: &str| Failure::internal(node_error(&e, call, path));
    let mut wanted: Vec<&Skill> = library
        .iter()
        .filter(|s| enabled.contains(&s.name))
        .collect();
    let shared: Vec<&Skill> = company
        .iter()
        .filter(|s| !wanted.iter().any(|w| w.name == s.name))
        .collect();
    wanted.extend(&shared);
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
            let linked = if shared.iter().any(|s| s.name == skill.name) {
                fs::read_link(&entry).is_ok_and(|to| to == Path::new(&skill.path))
            } else {
                is_mesa_link(&entry, library_dir)
            };
            if linked {
                kept.push(label);
            } else if is_stale_mesa_link(&entry)
                || is_company_link(&entry)
                || fs::symlink_metadata(&entry).is_err()
            {
                // An earlier library's link goes, so the agent finds this one's skill.
                if fs::symlink_metadata(&entry).is_ok() {
                    fs::remove_file(&entry).map_err(|e| failed(e, "unlink", &entry))?;
                }
                fs::create_dir_all(folder).map_err(|e| failed(e, "mkdir", folder))?;
                std::os::unix::fs::symlink(&skill.path, &entry)
                    .map_err(|e| failed(e, "symlink", &entry))?;
                added.push(label);
            } else {
                conflicts.push(label);
            }
        }
        if !Path::new(folder).exists() {
            continue;
        }
        let found = entries(folder).map_err(|e| failed(e, "scandir", folder))?;
        for (entry_name, _) in found {
            let entry = format!("{folder}/{entry_name}");
            let mesa = is_mesa_link(&entry, library_dir)
                || is_stale_mesa_link(&entry)
                || is_company_link(&entry);
            if !wanted.iter().any(|s| s.name == entry_name) && mesa {
                fs::remove_file(&entry).map_err(|e| failed(e, "unlink", &entry))?;
                removed.push(format!("{name}/{entry_name}"));
            }
        }
    }
    let links: Vec<String> = added.iter().chain(&kept).cloned().collect();
    crate::git::exclude::exclude(dir, &links).ok_or_else(|| {
        Failure::internal(format!(
            "{dir}: the skill links could not be kept out of git"
        ))
    })?;
    Ok(Linked {
        added,
        removed,
        kept,
        conflicts,
        unknown,
    })
}

/// `skills.linkInto(project, folder)` as a session's start runs it: Mesa's library and the
/// skills the project enables, read before the session is written.
#[derive(Clone)]
pub struct Linker {
    library_dir: String,
    library: Vec<Skill>,
    enabled: Vec<String>,
    company: Vec<Skill>,
}

/// The project's Linker; `None` for the original to judge.
pub fn linker(call: &Call, project: &str) -> Option<Linker> {
    run_linker(call, Some(project), None)
}

/// `linkInto(project, folder, run)`: the Linker of a Skill run of `run` on `project` (General's
/// with none), with its skill too when it is one of Mesa's pipeline skills.
pub fn run_linker(call: &Call, project: Option<&str>, run: Option<&str>) -> Option<Linker> {
    let library_dir = library_dir().ok()?;
    let (_, mut enabled) = scope(call, project).ok()?;
    let pipeline = crate::sessions::run::headless::PIPELINE;
    if let Some(skill) = run.filter(|s| pipeline.contains(s) && !enabled.iter().any(|e| e == s)) {
        enabled.push(skill.to_owned());
    }
    if run == Some("import-notes") && !enabled.iter().any(|name| name == "obsidian-markdown") {
        enabled.push("obsidian-markdown".to_owned());
    }
    let library = read_library(&library_dir).ok()?;
    Some(Linker {
        library_dir,
        library,
        enabled,
        company: company(call),
    })
}

impl Linker {
    /// With the skills a session's record adds (its bot's) to its project's.
    pub(crate) fn with(&self, extra: Option<&Value>) -> Linker {
        let mut linker = self.clone();
        let names = extra.and_then(Value::as_array).into_iter().flatten();
        for name in names.filter_map(Value::as_str) {
            if !linker.enabled.iter().any(|e| e == name) {
                linker.enabled.push(name.to_owned());
            }
        }
        linker
    }

    /// Links them into `folder`; `None` when that fails (the start's warning).
    pub fn link(&self, folder: &str) -> Option<()> {
        let (dir, library) = (&self.library_dir, &self.library);
        link(dir, library, &self.enabled, &self.company, folder)
            .ok()
            .map(drop)
    }
}

/// `supportFiles`: every file under a skill folder but its SKILL.md, links skipped, sorted.
fn support_files(folder: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut pending = vec![String::new()];
    while !pending.is_empty() {
        let prefix = pending.remove(0);
        let dir = if prefix.is_empty() {
            folder.to_owned()
        } else {
            format!("{folder}/{prefix}")
        };
        for (name, kind) in entries_or_none(&dir) {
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
    files
}

/// An environment variable as `env.X || fallback` reads it.
fn env_or(name: &str, fallback: String) -> String {
    match std::env::var_os(name) {
        Some(v) if !v.is_empty() => v.to_string_lossy().into_owned(),
        _ => fallback,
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
fn native_roots(home: &str, claude: &str, project: Option<&str>) -> Vec<Root> {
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
    for (name, kind) in entries_or_none(&plugins) {
        if kind.is_dir() {
            roots.push(root(
                format!("{plugins}/{name}/skills"),
                "plugin",
                &["antigravity"],
            ));
        }
    }
    for (_, install, disabled) in installed_plugins(claude, project) {
        roots.push(Root {
            path: format!("{install}/skills"),
            scope: "plugin",
            providers: vec!["claude"],
            disabled,
        });
    }
    roots
}

/// Antigravity fallback in command precedence order, project skills last.
pub(crate) fn antigravity_skill_dirs(home: &str, project: Option<&str>) -> Vec<String> {
    native_roots(home, &format!("{home}/.claude"), project)
        .into_iter()
        .rev()
        .filter(|r| r.providers.contains(&"antigravity") && !r.disabled)
        .map(|r| r.path)
        .collect()
}

/// `installedPlugins` (agents/claude/plugins.ts): each install's plugin, folder and whether
/// Claude's `enabledPlugins` turns it off; a file that does not read is none.
pub(crate) fn installed_plugins(
    claude: &str,
    project: Option<&str>,
) -> Vec<(String, String, bool)> {
    let file = format!("{claude}/plugins/installed_plugins.json");
    let Some(Some(Value::Object(metadata))) = crate::shared::state::read_json(Path::new(&file))
    else {
        return Vec::new();
    };
    let Some(Value::Object(plugins)) = metadata.get("plugins") else {
        return Vec::new();
    };
    let enabled = settings_map(&format!("{claude}/settings.json"), "enabledPlugins");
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
                        (Some(p), Some(pp)) => {
                            absolute(pp).is_some() && absolute(pp) == absolute(p)
                        }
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
    found
}

/// inventory.ts `readSettings`'s `key` of Claude's settings when it is an object: none for a
/// file that does not read or parse (an array holds no skill's name).
fn settings_map(file: &str, key: &str) -> Map<String, Value> {
    match crate::shared::state::read_json(Path::new(file)) {
        Some(Some(Value::Object(settings))) => match settings.get(key) {
            Some(Value::Object(found)) => found.clone(),
            _ => Map::new(),
        },
        _ => Map::new(),
    }
}

/// `readSkill(folder, requireName)` after the file was found readable: none when it is not a
/// skill, or its text or YAML throws (inventory.ts reads that as invalid metadata).
fn read_skill(folder: &str, require_name: bool) -> Option<(String, String)> {
    let text = String::from_utf8_lossy(&fs::read(format!("{folder}/SKILL.md")).ok()?).into_owned();
    let frontmatter = crate::vault::reading::note::frontmatter(&text)?;
    let named = frontmatter.get("name").is_some_and(|n| match n {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        _ => true,
    });
    if require_name && !named {
        return None;
    }
    let base = Path::new(folder).file_name()?.to_string_lossy();
    frontmatter_skill(&frontmatter, Some(&base))
}

/// `skills read` and `skills write`: the listed skill's SKILL.md or one of its support files,
/// read or saved through the editor (projects/files.rs) in the skill's folder.
fn document(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.values.value("project");
    let rows = match inventory(call, project) {
        Ok(rows) => rows,
        Err(failure) => return Some(failure.answer(json)),
    };
    let id = call.arg("id");
    let file = call.values.value("file").unwrap_or("SKILL.md");
    let Some(row) = rows.iter().find(|r| r["id"] == id) else {
        let message = format!("skill {id} is unavailable");
        return Some(crate::cli::output::fail(json, "not_found", &message));
    };
    let listed = row["supportFiles"]
        .as_array()
        .is_some_and(|f| f.iter().any(|f| f == file));
    if file != "SKILL.md" && !listed {
        let name = row["name"].as_str().unwrap_or_default();
        let message = format!("{file} is not a listed support file of {name}");
        return Some(crate::cli::output::usage_error(json, &message));
    }
    let checkout =
        json!({"project": project.unwrap_or("global"), "path": row["path"], "registered": false});
    if call.name == "skills read" {
        return Some(match crate::projects::files::read(checkout, file, None) {
            Some(Ok(read)) => say_data(json, &read, read["text"].as_str().unwrap_or_default()),
            Some(Err((code, message))) => crate::cli::output::fail(json, code, &message),
            None => {
                let message = format!("{file} of skill {id} could not be read");
                crate::cli::output::fail(json, "internal", &message)
            }
        });
    }
    if row["writable"] != true {
        let why = row["readOnlyReason"]
            .as_str()
            .unwrap_or("Skill is read-only");
        return Some(crate::cli::output::usage_error(json, why));
    }
    let text = call.values.value("text").unwrap_or_default();
    let revision = call.values.value("revision").unwrap_or_default();
    let changed = crate::projects::files::change("write", checkout, file, "", text, Some(revision));
    Some(crate::projects::files::changed_answer(
        json,
        changed,
        &format!("saved {file}"),
    ))
}

/// `skills list [project]`: `skillInventory`.
fn list(call: &Call) -> Result<ExitCode, Failure> {
    let rows = inventory(call, call.one("project"))?;
    Ok(list_answer(call, rows))
}

/// `skillInventory` for `project`: the library's skills and the providers' own, sorted.
fn inventory(call: &Call, project: Option<&str>) -> Result<Vec<Map<String, Value>>, Failure> {
    let library_dir = library_dir()?;
    let library = read_library(&library_dir)?;
    let (dir, enabled) = scope(call, project)?;
    let home = crate::profile::context::home();
    let codex = env_or("CODEX_HOME", format!("{home}/.codex"));
    let disabled = codex_disabled(&format!("{codex}/config.toml"))?;
    let claude = env_or("CLAUDE_CONFIG_DIR", format!("{home}/.claude"));
    let overrides = settings_map(&format!("{claude}/settings.json"), "skillOverrides");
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
                linked |= is_mesa_link(&format!("{dir}/{d}/{}", skill.name), &library_dir);
            }
            row.insert("linked".into(), json!(linked));
        }
        row.insert("id".into(), json!(skill.path));
        row.insert("path".into(), json!(skill.path));
        row.insert("scope".into(), json!("mesa"));
        row.insert("providers".into(), json!(AGENTS));
        row.insert("supportFiles".into(), json!(support_files(&skill.path)));
        row.insert("writable".into(), json!(false));
        row.insert("readOnlyReason".into(), json!("Mesa ships this skill"));
        row.insert("conflicts".into(), json!([]));
        row.insert("disabledFor".into(), json!([]));
        row.insert("precedence".into(), json!("only-discovered-source"));
        rows.push(row);
    }
    let place = crate::library::place::Place::here(call);
    let joined = crate::library::company::in_use(&place)?;
    let mut shared = Vec::new();
    let names = joined.as_ref().map(|state| place.listed(state));
    for name in names.unwrap_or_default() {
        let Some(state) = &joined else { break };
        // What is in use, a person's own copy too; one switched off has only the library's text.
        let used = place.skills().join(&name);
        let path = if used.exists() {
            used.display().to_string()
        } else {
            format!("{}/current/skills/{name}", place.dir.display())
        };
        let Some((_, description)) = read_skill(&path, true) else {
            continue;
        };
        let mut row = Map::new();
        row.insert("name".into(), json!(name));
        row.insert("source".into(), json!("company"));
        row.insert("enabled".into(), json!(!state.off.contains(&name)));
        row.insert("description".into(), json!(description));
        row.insert("id".into(), json!(path));
        row.insert("path".into(), json!(path));
        row.insert("scope".into(), json!("company"));
        row.insert("providers".into(), json!(AGENTS));
        row.insert("supportFiles".into(), json!(support_files(&path)));
        row.insert("writable".into(), json!(false));
        let reason = format!("{} shares this skill", state.name);
        row.insert("readOnlyReason".into(), json!(reason));
        row.insert("conflicts".into(), json!([]));
        row.insert("disabledFor".into(), json!([]));
        row.insert("precedence".into(), json!("only-discovered-source"));
        rows.push(row);
        shared.push(path);
    }
    let own = library.iter().map(|s| &s.path).chain(&shared);
    let library_paths: Vec<String> = own.filter_map(|path| real(path)).collect();
    let mut seen: Vec<(String, usize)> = Vec::new();
    for root in native_roots(&home, &claude, dir.as_deref()) {
        for (name, kind) in entries_or_none(&root.path) {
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
                read_skill(&path, root.providers.iter().any(|a| *a != "claude"))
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
            row.insert("supportFiles".into(), json!(support_files(&path)));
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
        let name = rows[at]["name"].as_str().unwrap_or_default().to_owned();
        let providers = texts(&rows[at], "providers");
        let mut off = texts(&rows[at], "disabledFor");
        if providers.iter().any(|p| p == "claude")
            && overrides.get(&name) == Some(&json!("off"))
            && !off.iter().any(|d| d == "claude")
        {
            off.push("claude".into());
        }
        let skill_file = format!("{}/SKILL.md", rows[at]["path"].as_str().unwrap_or_default());
        if providers.iter().any(|p| p == "codex")
            && Path::new(&skill_file).exists()
            && real(&skill_file).is_some_and(|r| disabled.contains(&r))
        {
            off.push("codex".into());
        }
        let row = &mut rows[at];
        row["disabledFor"] = json!(off);
        if row["source"] != "mesa" && off.len() == providers.len() {
            row["enabled"] = json!(false);
        }
        let path = rows[at]["path"].as_str().unwrap_or_default().to_owned();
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
        let cmp =
            |k: &str| crate::shared::text::collate::locale_cmp(&text_of(a, k), &text_of(b, k));
        cmp("name").then_with(|| cmp("path"))
    });
    Ok(rows)
}

/// `skills list`'s answer: the rows, and a table of name, status, providers and path.
fn list_answer(call: &Call, rows: Vec<Map<String, Value>>) -> ExitCode {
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
        crate::cli::columns::columns(&refs).join("\n")
    };
    let data = Value::Array(rows.into_iter().map(Value::Object).collect());
    say_data(call.json, &data, &text)
}

/// `codexDisabledSkills`: the real paths Codex's config.toml turns off (`[[skills.config]]` with
/// `enabled = false` and an absolute `path`); core's invalid_config for one that does not read.
fn codex_disabled(config: &str) -> Result<Vec<String>, Failure> {
    if !Path::new(config).exists() {
        return Ok(Vec::new());
    }
    let parsed = fs::read(config)
        .ok()
        .and_then(|bytes| crate::shared::formats::toml::parse(&String::from_utf8_lossy(&bytes)));
    // Keep the reason free of config contents, which may contain credentials.
    let parsed = parsed.ok_or_else(|| {
        let message = format!("{config}: cannot read Codex skill configuration");
        Failure::new("invalid_config", message)
    })?;
    let Some(Value::Array(entries)) = parsed.get("skills").and_then(|s| s.get("config")) else {
        return Ok(Vec::new());
    };
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry.get("path").and_then(Value::as_str);
        let Some(path) = path.filter(|p| p.starts_with('/')) else {
            continue;
        };
        if entry.get("enabled") == Some(&Value::Bool(false)) {
            let path = absolute(path).unwrap_or_else(|| path.to_owned());
            paths.push(real(&path).unwrap_or(path));
        }
    }
    Ok(paths)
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
