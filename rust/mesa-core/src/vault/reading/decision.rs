//! Resolve a private decision against its current project, contents and supersession links.
use crate::vault::{reading::note, save, tidy::supersede};
use std::path::Path;

const UNAVAILABLE: &str = "Decision unavailable in this project";
const SUPERSEDED: &str = "Decision superseded. Pin its replacement.";

pub(crate) fn decision(
    vault: &str,
    project: &str,
    path: &str,
    listed: bool,
) -> Result<(String, String), &'static str> {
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
    let body = body.trim();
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
