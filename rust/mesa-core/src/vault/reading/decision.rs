//! Resolve a private decision against its current project, contents and supersession links.
use crate::vault::{reading::note, save, tidy::supersede};
use std::path::Path;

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

pub(crate) fn matching_fix<'a>(
    vault: &str,
    project: &str,
    items: &'a [serde_json::Map<String, serde_json::Value>],
    query: &str,
) -> Option<&'a str> {
    use super::{project_context, search};
    let words = search::content_words(query);
    items
        .iter()
        .rev()
        .filter(|item| item.get("project").is_some_and(|p| p == project))
        .filter_map(|item| item.get("path")?.as_str())
        .find(|path| {
            let Ok((source, fields, offset)) = read(vault, project, path, true) else {
                return false;
            };
            if fields.get("impact").is_some() {
                return false;
            }
            let body = &source[offset..];
            let title = project_context::full_title(path, &fields, body).unwrap_or_default();
            search::passage(body, &title, &words).is_some_and(|p| p.shared.len() == words.len())
        })
}

pub(crate) fn decision(
    vault: &str,
    project: &str,
    path: &str,
    listed: bool,
) -> Result<(String, String), &'static str> {
    let (source, _, offset) = read(vault, project, path, listed)?;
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
