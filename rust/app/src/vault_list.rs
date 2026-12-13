//! `vault list` (vault/inventory.ts `listVault`, item.ts): every item under the vault but its
//! internals, sorted by path, each with its kind, category, project, size and change time. A link,
//! a folder that does not open, anything neither file nor folder, a note with a carriage return,
//! or frontmatter yaml.rs leaves to the original goes there.

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::UNIX_EPOCH;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};

const KINDS: [&str; 5] = ["markdown", "canvas", "base", "attachment", "other"];
const CATEGORIES: [&str; 9] = [
    "raw", "wiki", "projects", "receipts", "daily", "index", "log", "agents", "user",
];
/// Obsidian's attachment formats: images, audio, video, and PDF.
const ATTACHMENTS: [&str; 20] = [
    "avif", "bmp", "gif", "jpeg", "jpg", "png", "svg", "webp", "3gp", "flac", "m4a", "mp3", "ogg",
    "wav", "mkv", "mov", "mp4", "ogv", "webm", "pdf",
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let vault = config["vault"].as_str()?;
    let items = match listed(call, vault)? {
        Ok(items) => items,
        Err(code) => return Some(code),
    };
    let rows: Vec<Vec<&str>> = items
        .iter()
        .map(|i| {
            let field = |k: &str| i.get(k).and_then(Value::as_str).unwrap_or("-");
            vec![
                field("kind"),
                field("category"),
                field("project"),
                field("path"),
            ]
        })
        .collect();
    let total = items.len();
    let mut lines = crate::columns::columns(&rows);
    lines.push(format!(
        "{total} {} in {vault}",
        if total == 1 { "item" } else { "items" }
    ));
    let data = json!({"vault": vault, "total": total, "items": items});
    Some(say_data(json, &data, &lines.join("\n")))
}

/// `listVault(vault, filter)` of `call`'s --project and --type: a type neither a kind nor a
/// category is usage, a missing vault not_found.
pub(crate) fn listed(
    call: &Call,
    vault: &str,
) -> Option<Result<Vec<Map<String, Value>>, ExitCode>> {
    let json = call.json;
    let kind = call.values.value("type");
    if let Some(kind) = kind
        && !KINDS.contains(&kind)
        && !CATEGORIES.contains(&kind)
    {
        let message = format!(
            "a vault item's type is a kind ({}) or a category ({}), not {kind}",
            KINDS.join(", "),
            CATEGORIES.join(", ")
        );
        return Some(Err(usage_error(json, &message)));
    }
    if let Err(code) = crate::vault_scope::require_folder(json, vault) {
        return Some(Err(code));
    }
    let mut items = inventory(vault)?;
    let project = call.values.value("project");
    items.retain(|i: &Map<String, Value>| {
        project.is_none_or(|p| i.get("project").and_then(Value::as_str) == Some(p))
            && kind.is_none_or(|k| i["kind"] == k || i["category"] == k)
    });
    Some(Ok(items))
}

/// `listVault` with no filter: every item, sorted by path as `<` orders them (UTF-16 units).
pub(crate) fn inventory(vault: &str) -> Option<Vec<Map<String, Value>>> {
    let mut items = Vec::new();
    walk(Path::new(vault), "", &mut items)?;
    items.sort_by(|a, b| {
        let key = |i: &Map<String, Value>| i["path"].as_str().unwrap_or_default().to_owned();
        key(a).encode_utf16().cmp(key(b).encode_utf16())
    });
    Some(items)
}

/// Every item under `folder`, its internals aside.
fn walk(vault: &Path, folder: &str, items: &mut Vec<Map<String, Value>>) -> Option<()> {
    for child in fs::read_dir(vault.join(folder)).ok()? {
        let child = child.ok()?;
        let name = child.file_name().into_string().ok()?;
        if crate::vault_scope::is_internal(&name) {
            continue;
        }
        let path = if folder.is_empty() {
            name
        } else {
            format!("{folder}/{name}")
        };
        let kind = child.file_type().ok()?;
        if kind.is_dir() {
            walk(vault, &path, items)?;
        } else if kind.is_file() {
            items.push(item(vault, path)?);
        } else {
            return None;
        }
    }
    Some(())
}

/// One file as `entry` lists it: a note's project read from its frontmatter.
fn item(vault: &Path, path: String) -> Option<Map<String, Value>> {
    let file = vault.join(&path);
    let meta = fs::symlink_metadata(&file).ok()?;
    let kind = kind_of(&path);
    let frontmatter = if kind == "markdown" {
        project_of(&fs::read_to_string(&file).ok()?)?
    } else {
        None
    };
    let mut listed = Map::new();
    listed.insert("path".into(), json!(path));
    listed.insert("kind".into(), json!(kind));
    listed.insert("category".into(), json!(category(&path)));
    if let Some(project) = frontmatter.or_else(|| path_project(&path)) {
        listed.insert("project".into(), json!(project));
    }
    listed.insert("size".into(), json!(meta.len()));
    // fs.Stats `mtime`: `new Date(Math.round(sec * 1e3 + nsec / 1e6))`.
    let since = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let ms = since.as_secs() as f64 * 1e3 + f64::from(since.subsec_nanos()) / 1e6;
    listed.insert(
        "modified".into(),
        json!(crate::state::iso((ms + 0.5).floor() as i64)),
    );
    Some(listed)
}

/// A path's extension, lowercase, without its dot; none for a dotfile's name.
fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(dot) if dot > 0 => name[dot + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// `itemKind`.
fn kind_of(path: &str) -> &'static str {
    match extension(path).as_str() {
        "md" => "markdown",
        "canvas" => "canvas",
        "base" => "base",
        ext if ATTACHMENTS.contains(&ext) => "attachment",
        _ => "other",
    }
}

/// `itemCategory`: the layout folder an item is in, the layout note it is, or `user`.
fn category(path: &str) -> &'static str {
    match path.split_once('/') {
        None => match path {
            "index.md" => "index",
            "log.md" => "log",
            "AGENTS.md" => "agents",
            _ => "user",
        },
        Some((top, _)) => CATEGORIES[..5]
            .iter()
            .find(|c| **c == top)
            .copied()
            .unwrap_or("user"),
    }
}

/// `itemProject` without frontmatter: `<name>` for `projects/<name>.md` and under `projects/<name>/`.
fn path_project(path: &str) -> Option<String> {
    let mut parts = path.split('/');
    if parts.next()? != "projects" {
        return None;
    }
    let name = parts.next().filter(|n| !n.is_empty())?;
    if parts.next().is_some() {
        return Some(name.to_string());
    }
    (extension(name) == "md").then(|| name[..name.len() - 3].to_string())
}

/// `parseNote`'s frontmatter: the YAML between the fences, `{}` with none (or an empty one);
/// `None` for a note with CRs or YAML yaml.rs leaves to the original.
pub fn frontmatter(text: &str) -> Option<Value> {
    Some(note(text)?.0)
}

/// `parseNote`: the frontmatter as `frontmatter` reads it, and the body after the fences.
pub fn note(text: &str) -> Option<(Value, &str)> {
    if text.contains('\r') {
        return None;
    }
    if !text.starts_with("---\n") {
        return Some((json!({}), text));
    }
    // The closing fence is looked for from the opening one's newline on.
    let Some(at) = text[3..].find("\n---\n") else {
        return Some((json!({}), text));
    };
    let body = &text[3 + at + 5..];
    let yaml = &text[4..(3 + at + 1).max(4)];
    // An empty one parses to null.
    if yaml.chars().all(|c| c == ' ' || c == '\n') {
        return Some((json!({}), body));
    }
    match crate::yaml::parse(yaml)? {
        Value::Null => Some((json!({}), body)),
        value => Some((value, body)),
    }
}

/// `parseNote`'s frontmatter `project:` when a non-empty string: `Some(None)` without one,
/// `None` for a note the original reads.
fn project_of(text: &str) -> Option<Option<String>> {
    let frontmatter = frontmatter(text)?;
    Some(
        frontmatter
            .get("project")
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
            .map(String::from),
    )
}
