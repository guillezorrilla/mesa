//! The vault notes of the chosen projects, at the same path in the target's vault, so a link between
//! two of them leads where it did.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use super::index as index_lines;
use super::item::{Shelf, Unit};
use super::lists::List;
use super::side::Side;
use super::sort::{Look, Sorted, Verdict};
use crate::cli::output::Failure;
use crate::vault::links::{Index, Resolution, index, resolve_links};

type Listed = Map<String, Value>;

/// Everything in the vault of `side`; nothing when there is none yet.
pub(super) fn inventory(side: &Side) -> Result<Vec<Listed>, Failure> {
    if !side.vault.exists() {
        return Ok(Vec::new());
    }
    let vault = side.vault.display().to_string();
    crate::vault::list::inventory_all(&vault)
        .ok_or_else(|| Failure::internal(format!("{vault}: an item in the vault does not read")))
}

fn str_of<'a>(item: &'a Listed, key: &str) -> &'a str {
    item.get(key).and_then(Value::as_str).unwrap_or_default()
}

struct Note {
    path: String,
    kind: &'static str,
    text: String,
    verdict: Verdict,
}

/// The notes a note links, and the link's place in its body.
fn links(known: &Index, path: &str, text: &str) -> Vec<(String, crate::vault::links::Link)> {
    let body = crate::vault::list::parse_note(text).map_or(text, |(_, body)| body);
    let all = resolve_links(known, path, body).unwrap_or_default();
    let led = all.into_iter().filter_map(|link| match &link.resolution {
        Resolution::Resolved(to) => Some((to.clone(), link)),
        _ => None,
    });
    led.collect()
}

pub(super) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let items = inventory(look.from)?;
    let paths: Vec<&str> = items.iter().map(|i| str_of(i, "path")).collect();
    let known = index(&paths);
    let (mut notes, mut rest) = (Vec::new(), BTreeMap::new());
    let mut days = 0;
    for item in &items {
        let (path, category) = (str_of(item, "path"), str_of(item, "category"));
        // Receipts are receipts.rs's, a bot's notes bots.rs's.
        if ["receipts", "index", "log", "agents"].contains(&category) || path.starts_with("bots/") {
            continue;
        }
        let project = item.get("project").and_then(Value::as_str);
        let chosen = project.is_some_and(|p| look.chosen(p));
        if project.is_some() && !chosen {
            continue;
        }
        let kind = if category == "raw" { "import" } else { "note" };
        if let Some(why) = item.get("unavailable").and_then(Value::as_str) {
            if chosen || look.names.named(path).ours {
                let unit = Unit::new(kind, path, path);
                sorted.put(look, unit, Verdict::Stays(format!("it is {why}")));
            }
            continue;
        }
        let whole = ["markdown", "canvas", "base"].contains(&str_of(item, "kind"));
        if !whole {
            rest.insert(path.to_owned(), Vec::new());
            continue;
        }
        let bytes = std::fs::read(look.from.vault.join(path)).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let said = format!("{path}\n{text}");
        if category == "daily" {
            days += usize::from(look.names.named(&said).ours);
            continue;
        }
        let verdict = match chosen {
            true => Verdict::unless(look.others(&said)),
            false if look.names.named(&said).ours => {
                look.ask("it has no project, and names one that moves", &said)
            }
            false => {
                rest.insert(path.to_owned(), Vec::new());
                continue;
            }
        };
        notes.push(Note {
            path: path.to_owned(),
            kind,
            text,
            verdict,
        });
    }
    if days > 0 {
        let message =
            format!("{days} daily notes name them and stay: each is one day of everything");
        sorted.notes.push(message);
    }
    linked(look, &items, &known, &mut notes, rest);
    place(look, sorted, &known, notes)
}

/// Adds what the notes that move link and no project owns: a picture only they show goes along, any
/// other thing is the person's to decide.
fn linked(
    look: &Look,
    items: &[Listed],
    known: &Index,
    notes: &mut Vec<Note>,
    mut rest: BTreeMap<String, Vec<String>>,
) {
    let going = |note: &Note| {
        let taken = look.take.contains(&format!("{}:{}", note.kind, note.path));
        matches!(note.verdict, Verdict::Goes) || taken
    };
    let mut also: BTreeSet<String> = BTreeSet::new();
    for note in notes.iter() {
        for (to, link) in links(known, &note.path, &note.text) {
            if let Some(from) = rest.get_mut(&to) {
                from.push(note.path.clone());
                if link.embed && !to.ends_with(".md") && going(note) {
                    also.insert(to);
                }
            }
        }
    }
    let everyone = items.iter().map(|i| str_of(i, "path"));
    let everyone: Vec<&str> = everyone.filter(|p| p.ends_with(".md")).collect();
    let ours: BTreeSet<&str> = notes
        .iter()
        .filter(|n| going(n))
        .map(|n| n.path.as_str())
        .collect();
    // Who else shows a picture.
    let mut shared: BTreeSet<String> = BTreeSet::new();
    if !also.is_empty() {
        for path in everyone.iter().filter(|p| !ours.contains(*p)) {
            let text = std::fs::read_to_string(look.from.vault.join(path)).unwrap_or_default();
            shared.extend(links(known, path, &text).into_iter().map(|(to, _)| to));
        }
    }
    let mut added = Vec::new();
    for (path, from) in rest.into_iter().filter(|(_, from)| !from.is_empty()) {
        let alone = also.contains(&path) && !shared.contains(&path);
        let text = match path.ends_with(".md") {
            true => std::fs::read_to_string(look.from.vault.join(&path)).unwrap_or_default(),
            false => String::new(),
        };
        let why = format!("{} links it, and no project owns it", from[0]);
        let verdict = match alone {
            true => Verdict::unless(look.others(&path)),
            false => look.ask(&why, &format!("{path}\n{text}")),
        };
        added.push(Note {
            path,
            kind: "note",
            text,
            verdict,
        });
    }
    notes.extend(added);
}

fn place(look: &Look, sorted: &mut Sorted, known: &Index, notes: Vec<Note>) -> Result<(), Failure> {
    let lines = index_lines::by_note(look.from)?;
    let going: BTreeSet<String> = notes
        .iter()
        .filter(|n| match n.verdict {
            Verdict::Goes => true,
            Verdict::Ask(_) => look.take.contains(&format!("{}:{}", n.kind, n.path)),
            Verdict::Stays(_) => false,
        })
        .map(|n| n.path.clone())
        .collect();
    let there = index_lines::paths(look.to)?;
    let after: BTreeSet<&str> = there.iter().chain(&going).map(String::as_str).collect();
    let after = index(&after.into_iter().collect::<Vec<&str>>());
    let mut broken = BTreeSet::new();
    for note in notes {
        let title = note.path.rsplit('/').next().unwrap_or_default();
        let mut unit = Unit::new(note.kind, &note.path, title.trim_end_matches(".md"));
        let next = relinked(known, &after, &note).map(String::into_bytes);
        if going.contains(&note.path) {
            let own = links(known, &note.path, &note.text).into_iter();
            let lost = own.filter(|(to, _)| !going.contains(to) && !there.contains(to));
            broken.extend(lost.map(|(to, _)| to));
        }
        unit.file(look.from, Shelf::Vault(note.path.clone()), next)?;
        // A line that names another project stays; the note is found without it.
        for line in lines.get(&note.path).into_iter().flatten() {
            if look.others(line).is_none() {
                unit.entry(List::Index, line, &json!(line), &json!(line));
            }
        }
        sorted.put(look, unit, note.verdict);
    }
    if !broken.is_empty() {
        let all: Vec<String> = broken.into_iter().collect();
        let message = format!(
            "Links to {} notes that stay will lead nowhere: {}",
            all.len(),
            all.join(", ")
        );
        sorted.notes.push(message);
    }
    Ok(())
}

/// The note with each link that would lead to another note in the target written with its whole path;
/// none when all lead where they did.
fn relinked(before: &Index, after: &Index, note: &Note) -> Option<String> {
    let body = crate::vault::list::parse_note(&note.text).map_or(&*note.text, |(_, body)| body);
    let start = note.text.len() - body.len();
    let now = resolve_links(after, &note.path, body)?;
    let mut text = note.text.clone();
    let mut changed = false;
    // From the last on, so the places of the others stay.
    let all: Vec<_> = links(before, &note.path, &note.text).into_iter().collect();
    for (to, link) in all.into_iter().rev() {
        let lost =
            now.iter()
                .find(|n| n.start == link.start)
                .is_some_and(|n| match &n.resolution {
                    Resolution::Resolved(there) => *there != to,
                    Resolution::Ambiguous(_) => true,
                    Resolution::Broken => false,
                });
        if !lost || link.markdown {
            continue;
        }
        let path = to.strip_suffix(".md").unwrap_or(&to);
        let whole = link.text.replacen(&link.target, path, 1);
        text.replace_range(start + link.start..start + link.end, &whole);
        changed = true;
    }
    changed.then_some(text)
}
