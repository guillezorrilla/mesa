//! Resolve a private decision against its current project, contents and supersession links.
use crate::vault::{reading::note, save, tidy::supersede};
use std::path::Path;

pub(crate) const LESSON_SOURCE: &str = "mesa_impact_source";
pub(super) const IMPACT_LIMIT: u64 = 16 << 10;
/// Keep generated lesson files private even when an edit breaks their YAML.
pub(crate) fn private_lesson(file: &Path, source: Option<&serde_json::Value>) -> bool {
    source.is_some()
        || file
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|name| name.get(10..))
            .is_some_and(|suffix| suffix.to_ascii_lowercase().starts_with("-impact-lesson-"))
}

const UNAVAILABLE: &str = "Decision unavailable in this project";
const SUPERSEDED: &str = "Decision superseded. Pin its replacement.";

fn read(
    vault: &str,
    project: &str,
    path: &str,
    listed: bool,
) -> Result<(String, serde_json::Value, usize), &'static str> {
    if !path.starts_with("wiki/decisions/")
        || !path.ends_with(".md")
        || path.len() > 300
        || path.chars().any(char::is_control)
        || save::scope(vault, path) != Some(Ok(true))
    {
        return Err(UNAVAILABLE);
    }
    if !listed && !crate::vault::reading::list::exact_path(vault, path) {
        return Err(UNAVAILABLE);
    }
    let source = std::fs::read_to_string(Path::new(vault).join(path)).map_err(|_| UNAVAILABLE)?;
    let (fields, body) = note::parse_note(&source).ok_or(UNAVAILABLE)?;
    if fields["type"] != "decision" || fields["project"] != project {
        return Err(UNAVAILABLE);
    }
    // A dangling replacement must never bring a retired rule back.
    if supersede::replaced_by(vault, &fields).is_some() || fields.get("superseded_by").is_some() {
        return Err(SUPERSEDED);
    }
    let offset = source.len() - body.len();
    Ok((source, fields, offset))
}

pub(crate) struct Fix {
    pub path: String,
    pub project: String,
    pub words: std::collections::HashSet<String>,
}

pub(crate) struct Fixes {
    pub items: Vec<Fix>,
    pub incomplete: std::collections::HashSet<String>,
}

/// Read the project decisions once per report. Unknown coverage cannot justify another lesson.
pub(crate) fn fixes(vault: &str, deadline: std::time::Instant) -> Option<Fixes> {
    use super::{list, search};
    let mut fixes = Vec::new();
    let mut incomplete = std::collections::HashSet::new();
    for item in list::decisions_before(vault, Some(deadline))?
        .into_iter()
        .rev()
    {
        if std::time::Instant::now() >= deadline {
            return None;
        }
        if item.contains_key("unavailable") {
            incomplete.insert(item.get("project")?.as_str()?.to_owned());
            continue;
        }
        let Some(project) = item.get("project").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let path = item["path"].as_str()?;
        let Ok((source, fields, offset)) = read(vault, project, path, true) else {
            continue;
        };
        if private_lesson(Path::new(path), fields.get(LESSON_SOURCE)) {
            continue;
        }
        let words = search::content_words(&source[offset..])
            .into_iter()
            .collect();
        fixes.push(Fix {
            path: path.to_owned(),
            project: project.to_owned(),
            words,
        });
    }
    Some(Fixes {
        items: fixes,
        incomplete,
    })
}

pub(crate) fn decision(
    vault: &str,
    project: &str,
    path: &str,
    listed: bool,
) -> Result<(String, String), &'static str> {
    let (source, fields, offset) = read(vault, project, path, listed)?;
    if private_lesson(Path::new(path), fields.get(LESSON_SOURCE)) {
        return Err("Impact lessons can only be delivered within their approved scope");
    }
    extract(&source, offset)
}

pub(crate) fn lesson(
    vault: &str,
    project: &str,
    path: &str,
    moment: &str,
) -> Result<(String, String), &'static str> {
    // Reject an oversized edit before reading or parsing the decision on the prompt path.
    if !path.starts_with("wiki/decisions/")
        || path.split('/').any(|part| part == "..")
        || std::fs::symlink_metadata(Path::new(vault).join(path))
            .map_err(|_| UNAVAILABLE)?
            .len()
            > IMPACT_LIMIT
    {
        return Err(UNAVAILABLE);
    }
    let (source, fields, offset) = read(vault, project, path, false)?;
    if fields[LESSON_SOURCE] != moment {
        return Err(UNAVAILABLE);
    }
    extract(&source, offset)
}

fn extract(source: &str, offset: usize) -> Result<(String, String), &'static str> {
    let body = source[offset..].trim();
    let body = body
        .strip_prefix("# ")
        .and_then(|s| s.split_once('\n'))
        .map_or(body, |(_, rest)| rest);
    let text = body
        .split("\n## Rationale")
        .next()
        .unwrap_or_default()
        .trim();
    if text.is_empty() || text.encode_utf16().count() > 800 {
        return Err("The decision must be between 1 and 800 characters");
    }
    Ok((
        text.to_owned(),
        crate::shared::hash::sha256(source.as_bytes()),
    ))
}
