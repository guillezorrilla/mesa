//! `vault list` (vault/inventory.ts `listVault`, item.ts): every item under the vault but its
//! internals, sorted by path, each with its kind, category, project, size and change time. A link,
//! a folder that does not open, anything neither file nor folder, a note with a carriage return,
//! or frontmatter shared/formats/yaml.rs leaves to the original goes there.

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::UNIX_EPOCH;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};
use crate::vault::reading::note::{parse_note, project_in};

const KINDS: [&str; 5] = ["markdown", "canvas", "base", "attachment", "other"];
pub(crate) const CATEGORIES: [&str; 9] = [
    "raw", "wiki", "projects", "receipts", "daily", "index", "log", "agents", "user",
];
/// Obsidian's attachment formats: images, audio, video, and PDF.
const ATTACHMENTS: [&str; 20] = [
    "avif", "bmp", "gif", "jpeg", "jpg", "png", "svg", "webp", "3gp", "flac", "m4a", "mp3", "ogg",
    "wav", "mkv", "mov", "mp4", "ogv", "webm", "pdf",
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // ConfigSchema requires the vault's path.
    let vault = config["vault"].as_str().unwrap_or_default();
    let items = match listed(call, vault) {
        Some(Ok(items)) => items,
        Some(Err(code)) => return Some(code),
        None => return Some(crate::cli::output::fail(json, "internal", &unlisted(vault))),
    };
    let shown = |i: &Map<String, Value>| {
        let path = i.get("path").and_then(Value::as_str).unwrap_or("-");
        match i.get("unavailable").and_then(Value::as_str) {
            Some(why) => format!("{path} ({why})"),
            None => path.to_owned(),
        }
    };
    let shown: Vec<String> = items.iter().map(shown).collect();
    let rows: Vec<Vec<&str>> = items
        .iter()
        .zip(&shown)
        .map(|(i, shown)| {
            let field = |k: &str| i.get(k).and_then(Value::as_str).unwrap_or("-");
            vec![field("kind"), field("category"), field("project"), shown]
        })
        .collect();
    let total = items.len();
    let mut lines = crate::cli::columns::columns(&rows);
    lines.push(format!(
        "{total} {} in {vault}",
        if total == 1 { "item" } else { "items" }
    ));
    let data = json!({"vault": vault, "total": total, "items": items});
    Some(say_data(json, &data, &lines.join("\n")))
}

/// `listVault(vault, filter)` of `call`'s --project and --type: a type neither a kind nor a
/// category is usage, a missing vault not_found. A bot kept to its projects gets theirs alone.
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
    if let Err(code) = crate::vault::scope::require_folder(json, vault) {
        return Some(Err(code));
    }
    let Some(mut items) = inventory_all(vault) else {
        return Some(Err(crate::cli::output::fail(
            json,
            "internal",
            &unlisted(vault),
        )));
    };
    let project = call.values.value("project");
    let bot = match crate::bots::projects::kept_caller(call) {
        Ok(bot) => bot,
        Err(failure) => return Some(Err(failure.answer(json))),
    };
    items.retain(|i: &Map<String, Value>| {
        project.is_none_or(|p| i.get("project").and_then(Value::as_str) == Some(p))
            && bot.as_ref().is_none_or(|bot| of_bot(bot, i))
            && kind.is_none_or(|k| i["kind"] == k || i["category"] == k)
    });
    Some(Ok(items))
}

/// Whether `item` is for `bot`, one kept to its projects: of one of them, or its own notes.
fn of_bot(bot: &Value, item: &Map<String, Value>) -> bool {
    let path = item["path"].as_str().unwrap_or_default();
    let name = bot["name"].as_str().unwrap_or_default();
    path == crate::bots::note::path(name)
        || path.starts_with(&format!("bots/{name}/"))
        || item
            .get("project")
            .and_then(Value::as_str)
            .is_some_and(|project| crate::bots::projects::has(bot, project))
}

/// Why `inventory_all` gave nothing: readdirSync's error on the vault in Node's words, else an
/// entry under it that does not read.
pub(crate) fn unlisted(vault: &str) -> String {
    match fs::read_dir(vault) {
        Err(e) => crate::shared::state::node_error(&e, "scandir", vault),
        Ok(_) => format!("{vault}: an item in the vault does not read"),
    }
}

/// `listVault` with no filter, for callers that read every item: `None` when one is unavailable.
pub(crate) fn inventory(vault: &str) -> Option<Vec<Map<String, Value>>> {
    let items = inventory_all(vault)?;
    (!items.iter().any(|i| i.contains_key("unavailable"))).then_some(items)
}

/// `listVault` with no filter: every item, sorted by path as `<` orders them (UTF-16 units), an
/// unavailable one (a link out of scope or to a folder, a folder or file that does not open) with
/// why.
pub(crate) fn inventory_all(vault: &str) -> Option<Vec<Map<String, Value>>> {
    inventory_under(vault, &[])
}

pub(crate) fn inventory_under(vault: &str, roots: &[&str]) -> Option<Vec<Map<String, Value>>> {
    let mut items = Vec::new();
    walk(vault, "", &mut items, roots, None)?;
    items.sort_by(|a, b| {
        let key = |i: &Map<String, Value>| i["path"].as_str().unwrap_or_default().to_owned();
        key(a).encode_utf16().cmp(key(b).encode_utf16())
    });
    Some(items)
}

/// Inventory and vault read use exact names even on case-insensitive filesystems.
pub(crate) fn exact_path(vault: &str, path: &str) -> bool {
    let mut file = Path::new(vault).to_owned();
    for part in path.split('/') {
        let Ok(entries) = fs::read_dir(&file) else {
            return false;
        };
        if !entries.flatten().any(|e| e.file_name() == part) {
            return false;
        }
        file.push(part);
    }
    true
}

/// The task picker needs only the decision subtree, never the rest of a large vault.
pub(crate) fn decisions(vault: &str) -> Option<Vec<Map<String, Value>>> {
    decisions_before(vault, None)
}

pub(crate) fn decisions_before(
    vault: &str,
    deadline: Option<std::time::Instant>,
) -> Option<Vec<Map<String, Value>>> {
    let path = "wiki/decisions";
    if crate::vault::scope::out_of_scope(vault, path)?.0.is_some() {
        return None;
    }
    let folder = Path::new(vault).join(path);
    if !folder.try_exists().ok()? {
        return Some(Vec::new());
    }
    if !exact_path(vault, path) {
        return None;
    }
    let mut items = Vec::new();
    walk(vault, path, &mut items, &[], deadline)?;
    if items
        .iter()
        .any(|item| item["path"] == path && item.contains_key("unavailable"))
    {
        return None;
    }
    items.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    Some(items)
}

/// Every item under `folder`, its internals aside; a folder that does not open is one unreadable
/// item, the vault's own root an error (`None`).
fn walk(
    vault: &str,
    folder: &str,
    items: &mut Vec<Map<String, Value>>,
    roots: &[&str],
    deadline: Option<std::time::Instant>,
) -> Option<()> {
    let root = Path::new(vault);
    let children = match fs::read_dir(root.join(folder)) {
        Ok(children) => children,
        Err(_) if !folder.is_empty() => {
            let own = fs::symlink_metadata(root.join(folder)).ok()?;
            items.push(item(folder.to_owned(), &own, None, Some("unreadable"))?);
            return Some(());
        }
        Err(_) => return None,
    };
    for child in children {
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            return None;
        }
        let child = child.ok()?;
        let name = child.file_name().into_string().ok()?;
        if (!roots.is_empty() && !roots.contains(&name.as_str()))
            || crate::vault::scope::is_internal(&name)
        {
            continue;
        }
        let path = if folder.is_empty() {
            name
        } else {
            format!("{folder}/{name}")
        };
        let kind = child.file_type().ok()?;
        if kind.is_dir() {
            walk(vault, &path, items, &[], deadline)?;
        } else {
            items.push(entry(vault, path, kind.is_symlink(), deadline.is_some())?);
        }
    }
    Some(())
}

/// `entry`: one file (or link). Only a note in scope is read, for its frontmatter; a link is
/// followed only when its target is in scope, and never into a folder.
fn entry(vault: &str, path: String, link: bool, bounded: bool) -> Option<Map<String, Value>> {
    let file = Path::new(vault).join(&path);
    let own = fs::symlink_metadata(&file).ok()?;
    if link && let (Some(why), _) = crate::vault::scope::out_of_scope(vault, &path)? {
        return item(path, &own, None, Some(why));
    }
    let stat = if link {
        fs::metadata(&file).ok()?
    } else {
        own.clone()
    };
    if stat.is_dir() {
        return item(path, &own, None, Some("a folder link"));
    }
    if !stat.is_file() {
        return item(path, &own, None, Some("unreadable"));
    }
    if kind_of(&path) != "markdown" {
        return item(path, &stat, None, None);
    }
    if bounded && stat.len() > super::decision::IMPACT_LIMIT {
        use std::io::Read;
        let mut head = Vec::new();
        fs::File::open(&file)
            .ok()?
            .take(super::decision::IMPACT_LIMIT)
            .read_to_end(&mut head)
            .ok()?;
        let fields = super::note::frontmatter(&String::from_utf8_lossy(&head))?;
        return item(path, &stat, project_in(&fields), Some("too large"));
    }
    match fs::read(&file) {
        Err(_) => item(path, &stat, None, Some("unreadable")),
        Ok(bytes) => {
            let fields = parse_note(&String::from_utf8_lossy(&bytes))?.0;
            let mut listed = item(path, &stat, project_in(&fields), None)?;
            if super::decision::private_lesson(&file, fields.get(super::decision::LESSON_SOURCE)) {
                listed.insert("impactLesson".into(), json!(true));
            }
            if let Some(by) = crate::vault::tidy::supersede::replaced_by(vault, &fields) {
                listed.insert("supersededBy".into(), json!(by));
            } else if crate::vault::tidy::cited(&fields) {
                listed.insert("hasCitations".into(), json!(true));
            }
            Some(listed)
        }
    }
}

/// Scope and revocation are enforced only by Impact. Ordinary retrieval has no task scope.
pub(super) fn current(item: &Map<String, Value>) -> bool {
    !item.contains_key("supersededBy") && !item.contains_key("impactLesson")
}

/// `item`: one listed item from its stats, the project its frontmatter names, and why it is
/// unavailable.
fn item(
    path: String,
    meta: &fs::Metadata,
    frontmatter: Option<String>,
    unavailable: Option<&str>,
) -> Option<Map<String, Value>> {
    // fs.Stats `mtime`: `new Date(Math.round(sec * 1e3 + nsec / 1e6))`.
    let since = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let ms = since.as_secs() as f64 * 1e3 + f64::from(since.subsec_nanos()) / 1e6;
    let modified = crate::shared::state::iso((ms + 0.5).floor() as i64);
    let mut listed = listed_as(&path, frontmatter, meta.len(), modified);
    if let Some(why) = unavailable {
        listed.insert("unavailable".into(), json!(why));
    }
    Some(listed)
}

/// One listed item: what its path says of it, and the project its frontmatter names.
pub(crate) fn listed_as(
    path: &str,
    frontmatter: Option<String>,
    size: u64,
    modified: String,
) -> Map<String, Value> {
    let mut listed = Map::new();
    listed.insert("path".into(), json!(path));
    listed.insert("kind".into(), json!(kind_of(path)));
    listed.insert("category".into(), json!(category(path)));
    if let Some(project) = frontmatter.or_else(|| path_project(path)) {
        listed.insert("project".into(), json!(project));
    }
    listed.insert("size".into(), json!(size));
    listed.insert("modified".into(), json!(modified));
    listed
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
