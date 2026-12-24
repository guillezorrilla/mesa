//! The vault notes of the chosen projects, at the same path in the target's vault, so a link between
//! two of them leads where it did.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::shelves::index as index_lines;
use crate::profile::moves::shelves::lists::List;
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Look, Sorted, Verdict};
use crate::vault::reading::links::{Index, Resolution, index, resolve_links};

pub(in crate::profile::moves) type Listed = Map<String, Value>;

/// Everything in the vault of `side`; nothing when there is none yet.
pub(in crate::profile::moves) fn inventory(side: &Side) -> Result<Vec<Listed>, Failure> {
    if !side.vault.exists() {
        return Ok(Vec::new());
    }
    let vault = side.vault.display().to_string();
    let mut all = crate::vault::reading::list::inventory_all(&vault)
        .ok_or_else(|| Failure::internal(format!("{vault}: an item in the vault does not read")))?;
    // What a link leads to may be outside the vault.
    for item in &mut all {
        let path = side.vault.join(str_of(item, "path"));
        if std::fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink()) {
            item.entry("unavailable").or_insert_with(|| "a link".into());
        }
    }
    Ok(all)
}

fn str_of<'a>(item: &'a Listed, key: &str) -> &'a str {
    item.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn read(look: &Look, path: &str) -> String {
    let bytes = std::fs::read(look.from.vault.join(path)).unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

struct Note {
    path: String,
    kind: &'static str,
    text: String,
    verdict: Verdict,
}

impl Note {
    /// Whether it goes along, by itself or as the person said.
    fn goes(&self, look: &Look) -> bool {
        let taken = || {
            look.take
                .contains(&Unit::new(self.kind, &self.path, "").key())
        };
        match self.verdict {
            Verdict::Goes => true,
            Verdict::Ask(_) => look.whole || taken(),
            Verdict::Stays(_) => false,
        }
    }
}

/// What the note or canvas at `path` leads to, and whether it shows it.
fn leads(known: &Index, path: &str, text: &str) -> Vec<(String, bool)> {
    if path.ends_with(".canvas") {
        let canvas: Value = serde_json::from_str(text).unwrap_or_default();
        let nodes = canvas["nodes"].as_array().into_iter().flatten();
        let files = nodes.filter_map(|node| node["file"].as_str());
        return files.map(|file| (file.to_owned(), true)).collect();
    }
    let links = links(known, path, text).into_iter();
    links.map(|(to, link)| (to, link.embed)).collect()
}

/// The notes a note links, and the link's place in its body.
fn links(
    known: &Index,
    path: &str,
    text: &str,
) -> Vec<(String, crate::vault::reading::links::Link)> {
    let body = crate::vault::reading::list::parse_note(text).map_or(text, |(_, body)| body);
    let all = resolve_links(known, path, body).unwrap_or_default();
    let led = all.into_iter().filter_map(|link| match &link.resolution {
        Resolution::Resolved(to) => Some((to.clone(), link)),
        _ => None,
    });
    led.collect()
}

pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let paths: Vec<&str> = look.items.iter().map(|i| str_of(i, "path")).collect();
    let known = index(&paths);
    let (mut notes, mut rest) = (Vec::new(), BTreeMap::new());
    let mut days = 0;
    for item in look.items {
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
        if !whole && !chosen {
            rest.insert(path.to_owned(), Vec::new());
            continue;
        }
        let text = read(look, path);
        let said = format!("{path}\n{text}");
        if category == "daily" {
            days += usize::from(look.names.named(&said).ours);
            continue;
        }
        let verdict = match chosen {
            true => Verdict::unless(look.others(&said)),
            false if look.names.named(&said).ours => {
                look.ask("it has no project, but mentions one that you move", &said)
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
    if days > 0 && !look.whole {
        let message =
            format!("{days} daily notes name them and stay: each is one day of everything");
        sorted.notes.push(message);
    }
    linked(look, &known, &mut notes, rest);
    // With the whole vault every note a link leads to goes along.
    let all: Vec<&str> = if look.whole { paths } else { Vec::new() };
    place(look, sorted, &known, notes, &all)
}

/// Adds what the notes that move link and no project owns: a picture only they show goes along, any
/// other thing is the person's to decide.
fn linked(
    look: &Look,
    known: &Index,
    notes: &mut Vec<Note>,
    mut rest: BTreeMap<String, Vec<String>>,
) {
    let mut also: BTreeSet<String> = BTreeSet::new();
    for note in notes.iter() {
        for (to, shown) in leads(known, &note.path, &note.text) {
            if let Some(from) = rest.get_mut(&to) {
                from.push(note.path.clone());
                if shown && !to.ends_with(".md") && note.goes(look) {
                    also.insert(to);
                }
            }
        }
    }
    let everyone = look.items.iter().map(|i| str_of(i, "path"));
    let everyone: Vec<&str> = everyone
        .filter(|p| [".md", ".canvas"].iter().any(|end| p.ends_with(end)))
        .collect();
    let ours: BTreeSet<&str> = notes
        .iter()
        .filter(|n| n.goes(look))
        .map(|n| n.path.as_str())
        .collect();
    // Who else shows a picture.
    let mut shared: BTreeSet<String> = BTreeSet::new();
    if !also.is_empty() {
        for path in everyone.iter().filter(|p| !ours.contains(*p)) {
            let text = read(look, path);
            shared.extend(leads(known, path, &text).into_iter().map(|(to, _)| to));
        }
    }
    let mut added = Vec::new();
    for (path, from) in rest {
        // What is in it counts as well: a table or a drawing is text too.
        let said = || format!("{path}\n{}", read(look, &path));
        let verdict = match from.first() {
            Some(_) if also.contains(&path) && !shared.contains(&path) => {
                Verdict::unless(look.others(&said()))
            }
            Some(from) => look.ask(
                &format!("it has no project, but {} links to it", titled(from)),
                &said(),
            ),
            None if look.names.named(&path).ours => look.ask(
                "it has no project, but its name has one that you move",
                &said(),
            ),
            None => continue,
        };
        let text = match path.ends_with(".md") {
            true => read(look, &path),
            false => String::new(),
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

/// What a person calls the note at `path`: its file's name.
fn titled(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.trim_end_matches(".md")
}

fn place(
    look: &Look,
    sorted: &mut Sorted,
    known: &Index,
    notes: Vec<Note>,
    all: &[&str],
) -> Result<(), Failure> {
    let lines = match look.whole {
        // Then index.md goes in one piece, in its own order.
        true => BTreeMap::new(),
        false => index_lines::by_note(look.from, known)?,
    };
    let going = notes.iter().filter(|n| n.goes(look));
    let going = going.map(|n| n.path.clone());
    let going: BTreeSet<String> = going.chain(all.iter().map(|p| (*p).to_owned())).collect();
    let there = match look.to {
        Some(to) => index_lines::paths(to)?,
        None => Vec::new(),
    };
    let after: BTreeSet<&str> = there.iter().chain(&going).map(String::as_str).collect();
    let after = index(&after.into_iter().collect::<Vec<&str>>());
    let mut broken = BTreeSet::new();
    for note in notes {
        let mut unit = Unit::new(note.kind, &note.path, titled(&note.path));
        let next = relinked(known, &after, &going, &note).map(String::into_bytes);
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

/// The note with each link to one that goes along, and would lead to another in the target, written with
/// its whole path; none when all lead where they did. The path of a note that stays is not written.
fn relinked(
    before: &Index,
    after: &Index,
    going: &BTreeSet<String>,
    note: &Note,
) -> Option<String> {
    let body =
        crate::vault::reading::list::parse_note(&note.text).map_or(&*note.text, |(_, body)| body);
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
        if !lost || link.markdown || !going.contains(&to) {
            continue;
        }
        let path = to.strip_suffix(".md").unwrap_or(&to);
        let whole = link.text.replacen(&link.target, path, 1);
        text.replace_range(start + link.start..start + link.end, &whole);
        changed = true;
    }
    changed.then_some(text)
}
