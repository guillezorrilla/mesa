//! The lines tidy-ups took out of a bot's memory, whole, in the vault note
//! `bots/<name>/memory-archive.md`, each with what became of it.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::bots::note::{self, reports, text};
use crate::cli::output::Failure;

const HEADING: &str = "Archived";

pub(crate) fn path(name: &str) -> String {
    format!("{}/memory-archive.md", reports::folder(name))
}

/// A line of the archive: the one that left the memory, and under it what became of it on `day`.
fn entry(took: &Value, day: &str) -> String {
    let text = took["text"].as_str().unwrap_or_default();
    let to = took["to"].as_str().unwrap_or_default();
    let to = text::fact(to.lines().next().unwrap_or_default());
    let mark = match took["how"].as_str() {
        Some("merged") => format!("merged on {day} into: {to}"),
        Some("replaced") => format!("replaced on {day} by: {to}"),
        _ => format!("moved here on {day}"),
    };
    format!("- {text}\n  ({mark})")
}

/// Adds `took` to the archive of the bot `name`, or with `back` takes it out again, for a caller
/// that holds the vault's lock.
pub(crate) fn keep(
    vault: &Path,
    name: &str,
    took: &[Value],
    day: &str,
    back: bool,
) -> Result<(), Failure> {
    let path = path(name);
    let previous = note::there(vault, &path)?;
    if let Some((fields, _)) = &previous {
        crate::vault::save::refuse_foreign(&vault.join(&path), fields)?;
    }
    let was = previous.as_ref().map(|(fields, _)| fields);
    let mut body = previous.as_ref().map_or_else(
        || format!("# {name}: archived memory\n\nWhat tidying took out of [[bots/{name}]].\n\n## {HEADING}\n"),
        |(_, body)| body.clone(),
    );
    let mut pieces = text::pieces(&body, HEADING);
    for entry in took.iter().map(|took| entry(took, day)) {
        match back {
            false => pieces.push(entry),
            true => {
                if let Some(at) = pieces.iter().rposition(|piece| *piece == entry) {
                    pieces.remove(at);
                }
            }
        }
    }
    text::set_pieces(&mut body, HEADING, &pieces);
    if previous.as_ref().is_some_and(|(_, before)| *before == body) {
        return Ok(());
    }
    let mut fields = was.cloned().unwrap_or_default();
    fields.extend(Map::from_iter([
        ("type".to_owned(), json!("bot-memory-archive")),
        ("bot".to_owned(), json!(name)),
    ]));
    let now = crate::shared::state::now_ms();
    crate::vault::save::write_note(vault, &path, was, fields, &body, now)
        .ok_or_else(|| note::unwritten(vault, &path))
}

/// The archived lines, newest last, each with what became of it; none when there is no archive.
pub(crate) fn lines(vault: &Path, name: &str) -> Result<Option<Vec<Value>>, Failure> {
    let Some((_, body)) = note::there(vault, &path(name))? else {
        return Ok(None);
    };
    let line = |piece: &String| {
        let line = piece.strip_prefix("- ")?;
        let marked = line.rsplit_once("\n  (");
        let (line, mark) = marked.unwrap_or((line, ""));
        let mut shown = crate::bots::memory::view::line(line);
        shown["became"] = json!(mark.trim_end_matches(')'));
        Some(shown)
    };
    let pieces = text::pieces(&body, HEADING);
    Ok(Some(pieces.iter().filter_map(line).collect()))
}
