//! `mesa vault read org:<path>`: one company note as the reader shows it. Its links and backlinks lead to
//! the company's own notes alone, so none of them passes for one of the person's.

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::library::notes::content::PREFIX;
use crate::library::notes::shelf::{ABOUT, Note, Shelf};
use crate::vault::reading::links::{Index, Resolution, index, resolve_links};

/// The code fence a company note is quoted in.
const FENCE: &str = "untrusted-company-note";

/// The note at `given`, a path without `org:`.
pub fn read(shelf: Option<&Shelf>, given: &str) -> Result<Map<String, Value>, Failure> {
    let shown = format!("{PREFIX}{given}");
    let (refused, at) = crate::vault::scope::written(given);
    if let Some(why) = refused {
        return Err(Failure::usage(format!("vault path {shown} is {why}")));
    }
    let shelf = shelf.ok_or_else(|| {
        let message = format!("no item at {shown}: this profile has not joined a company library");
        Failure::new("not_found", message)
    })?;
    if let Some(why) = &shelf.problem {
        return Err(Failure::internal(why.clone()));
    }
    let note = shelf.notes.iter().find(|n| n.path == at).ok_or_else(|| {
        let message = format!("no item at {shown} in {}'s library", shelf.company);
        Failure::new("not_found", message)
    })?;
    let paths: Vec<&str> = shelf.notes.iter().map(|n| n.path.as_str()).collect();
    let links = index(&paths);
    let unread = || Failure::internal(format!("{shown} does not read"));
    let mut read = note.item.clone();
    read.insert("company".into(), json!(shelf.company));
    read.insert("about".into(), json!(ABOUT));
    read.insert("changed".into(), json!(note.changed));
    let back = shelf.notes.iter().filter(|n| links_to(n, &links, &at));
    let back: Vec<&Value> = back.map(|n| &n.item["path"]).collect();
    read.insert("backlinks".into(), json!(back));
    let mut preview =
        crate::vault::reading::read::markdown(&note.text, &links, &at).ok_or_else(unread)?;
    for link in preview["links"].as_array_mut().into_iter().flatten() {
        theirs(link);
    }
    read.extend(preview);
    Ok(read)
}

fn links_to(note: &Note, links: &Index, path: &str) -> bool {
    let body = crate::vault::reading::list::parse_note(&note.text).map_or("", |(_, body)| body);
    let found = resolve_links(links, &note.path, body).unwrap_or_default();
    let to = |r: &Resolution| matches!(r, Resolution::Resolved(p) if p == path);
    note.path != path && found.iter().any(|l| to(&l.resolution))
}

/// `link` with where it leads as a path that `mesa vault read` takes.
fn theirs(link: &mut Value) {
    let prefixed = |path: &Value| json!(format!("{PREFIX}{}", path.as_str().unwrap_or_default()));
    if link.get("path").is_some() {
        link["path"] = prefixed(&link["path"]);
    }
    if let Some(all) = link.get("candidates").and_then(Value::as_array) {
        link["candidates"] = all.iter().map(prefixed).collect();
    }
}

/// The same as text: the note whole in a fence it cannot end, after whose it is.
pub fn text(shelf: &Shelf, read: &Map<String, Value>) -> String {
    let path = read["path"].as_str().unwrap_or_default();
    let note = shelf.notes.iter().find(|n| n.item["path"] == path);
    let field = |key: &str| read["changed"][key].as_str().unwrap_or_default();
    let changed = match read["changed"].is_null() {
        true => String::new(),
        false => format!(", last changed {} by {}", field("at"), field("by")),
    };
    let fenced = crate::git::recipes::data_fence(FENCE, note.map_or("", |n| &n.text));
    format!(
        "{path} (markdown), from {}'s library{changed}\n{ABOUT}\n\n{fenced}",
        shelf.company
    )
}
