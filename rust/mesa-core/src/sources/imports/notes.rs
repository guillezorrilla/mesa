//! sources/import-notes.ts `writeNotes`: an import's notes, one import-notes Skill run for its
//! snapshots (planned where each note goes), its notes landed under the vault lock all or none,
//! each holding its keep blocks, a new one's index line, and the project hub's Imported links.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::skills::keep_sections::{KEEP_MARKER, kept_blocks, restore_kept};

/// `IMPORT_NOTES`.
const SKILL: &str = "import-notes";
/// `HUB_HEADING`.
const HUB_HEADING: &str = "## Imported";

/// One item's snapshot, as a Write notes run reads it.
pub struct Snap {
    pub source: String,
    pub id: String,
    pub title: String,
    pub url: String,
    pub snapshot: String,
}

/// What one Write notes run did: its `NotesRun`, the notes written by item URL, the locked ones.
pub struct Batch {
    pub notes: Value,
    pub written: Vec<(String, String)>,
    pub locked: Vec<String>,
}

/// A planned note: its item's snapshot and the note's path.
type Planned<'a> = (&'a Snap, String);
/// A note to write: its path, the note there now, its frontmatter, body and index title.
type Write = (String, Option<Note>, Map<String, Value>, String, String);

/// `wikilink(path)`.
fn wikilink(path: &str) -> String {
    format!("[[{}]]", path.strip_suffix(".md").unwrap_or(path))
}

/// `planNotes`: each item's note path, the note it has, else a new wiki/notes/<title slug>.md
/// (`-2` and on past one there); an item whose note is locked gets none and is named in `locked`.
fn plan<'a>(
    vault: &str,
    project: &str,
    snaps: &'a [Snap],
) -> Option<(Vec<Planned<'a>>, Vec<String>)> {
    let existing = crate::sources::imports::snapshots::import_notes(vault, project)?;
    let mut planned: Vec<(&Snap, String)> = Vec::new();
    let mut locked = Vec::new();
    for snap in snaps {
        let path = match existing.iter().find(|(url, _)| *url == snap.url) {
            Some((_, path)) => {
                if crate::sources::imports::snapshots::frontmatter(vault, path)?["locked"] == true {
                    locked.push(path.clone());
                    continue;
                }
                path.clone()
            }
            None => {
                let title = if snap.title.chars().any(|c| c.is_ascii_alphanumeric()) {
                    snap.title.clone()
                } else {
                    format!("{} {}", snap.source, snap.id)
                };
                // nameOf; shortcut: a title past ASCII is slugged without NFKD's folding.
                let name = crate::shared::text::slug::word_slug(&title, 80)
                    .unwrap_or_else(|| crate::shared::text::slug::truncated(&title, 80));
                let name = format!("wiki/notes/{name}");
                let taken = |p: &str| {
                    planned.iter().any(|(_, q)| q == p) || Path::new(vault).join(p).exists()
                };
                let mut path = format!("{name}.md");
                let mut n = 2;
                while taken(&path) {
                    path = format!("{name}-{n}.md");
                    n += 1;
                }
                path
            }
        };
        planned.push((snap, path));
    }
    Some((planned, locked))
}

/// `notesOf`: the agent's output as one body per note, each after its `<!-- note: <path> -->`
/// line; internal when it left one out.
fn bodies(output: &str, planned: &[(&Snap, String)]) -> Result<Vec<(String, String)>, Failure> {
    let mut marks: Vec<(usize, usize, &str)> = Vec::new();
    let mut at = 0;
    for raw in output.split('\n') {
        // `$` in multiline mode stops before a CR too.
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(path) = line
            .strip_prefix("<!-- note: ")
            .and_then(|l| l.strip_suffix(" -->"))
            .filter(|p| !p.is_empty() && !p.contains(char::is_whitespace))
        {
            marks.push((at, at + line.len(), path));
        }
        at += raw.len() + 1;
    }
    let mut found: Vec<(String, String)> = Vec::new();
    for (i, (_, end, path)) in marks.iter().enumerate() {
        let until = marks.get(i + 1).map_or(output.len(), |m| m.0);
        let body = crate::shared::formats::schema::js_trim(&output[*end..until]).to_owned();
        found.retain(|(p, _)| p != path);
        found.push((path.to_string(), body));
    }
    let missing: Vec<&str> = planned
        .iter()
        .filter(|(_, p)| !found.iter().any(|(q, b)| q == p && !b.is_empty()))
        .map(|(_, p)| p.as_str())
        .collect();
    if !missing.is_empty() {
        let message = format!(
            "the {SKILL} run returned no note for {}",
            missing.join(", ")
        );
        return Err(Failure::internal(message));
    }
    Ok(found)
}

/// `withImported`: the hub's body with a link to each note it does not link yet, in its Imported
/// keep block (added at its end when it has none).
fn with_imported(body: &str, planned: &[(&Snap, String)], path: &str) -> Result<String, Failure> {
    let lines: Vec<String> = planned
        .iter()
        .filter(|(_, p)| !body.contains(&wikilink(p)))
        .map(|(s, p)| {
            format!(
                "- {}: {}",
                wikilink(p),
                crate::shared::text::one_line::one_line(&s.title)
            )
        })
        .collect();
    if lines.is_empty() {
        return Ok(body.to_owned());
    }
    let lines = lines.join("\n");
    let head = format!("{KEEP_MARKER}\n{HUB_HEADING}\n");
    let blocks = kept_blocks(body, path)?;
    let Some(block) = blocks.iter().find(|b| b.starts_with(&head)) else {
        let trimmed = body.trim_end_matches(crate::shared::formats::schema::is_js_space);
        return Ok(format!("{trimmed}\n\n{head}\n{lines}\n{KEEP_MARKER}\n"));
    };
    let inner = block[..block.len() - KEEP_MARKER.len()]
        .trim_end_matches(crate::shared::formats::schema::is_js_space);
    let grown = format!("{inner}\n{lines}\n{KEEP_MARKER}");
    Ok(body.replacen(block, &grown, 1))
}

/// A note as `readNote` gives it: its frontmatter and body.
struct Note {
    fields: Map<String, Value>,
    body: String,
}

/// The note at `path` when there is one; core's invalid_config when it does not read.
fn read(vault: &str, path: &str) -> Result<Option<Note>, Failure> {
    let file = Path::new(vault).join(path);
    if !file.exists() {
        return Ok(None);
    }
    let unread = || {
        Failure::new(
            "invalid_config",
            format!("{}: not valid YAML", file.display()),
        )
    };
    let text = std::fs::read_to_string(&file).map_err(|_| unread())?;
    let (fields, body) = crate::vault::reading::note::note(&text).ok_or_else(unread)?;
    Ok(Some(Note {
        fields: fields.as_object().cloned().unwrap_or_default(),
        body: body.to_owned(),
    }))
}

/// `ownFields`.
fn own(fields: &Map<String, Value>) -> Map<String, Value> {
    fields
        .iter()
        .filter(|(k, _)| !crate::receipts::store::NOTE_FIELDS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// `landNotes`: under the vault lock, all or none, each planned note (`type: import`, its project,
/// URL and snapshot) holding exactly the keep blocks it had, a new one's index line, and the hub's
/// links; everything checked before the first write.
fn land(
    vault: &str,
    project: &str,
    planned: &[(&Snap, String)],
    bodies: &[(String, String)],
) -> Result<(), Failure> {
    let root = Path::new(vault);
    let lock = root.join(".mesa").join("lock");
    let busy = || crate::shared::state::locked_by("the vault", &lock, "vault");
    std::fs::create_dir_all(root.join(".mesa")).map_err(|_| busy())?;
    let landed = crate::shared::state::waited(&lock, 20, 250, || -> Result<(), Failure> {
        let page = crate::vault::save::ProjectHub::new(project);
        let hub_path = page.path;
        let hub = read(vault, &hub_path)?;
        let mut writes: Vec<Write> = Vec::new();
        for (snap, path) in planned {
            let previous = read(vault, path)?;
            let mut fields = previous
                .as_ref()
                .map(|p| own(&p.fields))
                .unwrap_or_default();
            fields.insert("type".into(), json!("import"));
            fields.insert("project".into(), json!(project));
            fields.insert("url".into(), json!(snap.url));
            fields.insert("snapshot".into(), json!(wikilink(&snap.snapshot)));
            let generated = bodies
                .iter()
                .find(|(p, _)| p == path)
                .map_or("", |(_, b)| b.as_str());
            let before = previous.as_ref().map_or("", |p| p.body.as_str());
            let body = restore_kept(generated, before, path)?;
            writes.push((path.clone(), previous, fields, body, snap.title.clone()));
        }
        let hub_body = with_imported(
            hub.as_ref().map_or(&page.body, |h| &h.body),
            planned,
            &hub_path,
        )?;
        if hub.as_ref().is_none_or(|h| h.body != hub_body) {
            let fields = match &hub {
                Some(h) => {
                    let mut fields = own(&h.fields);
                    fields.insert("project".into(), json!(project));
                    fields
                }
                None => page.fields,
            };
            writes.push((hub_path.clone(), hub, fields, hub_body, project.to_owned()));
        }
        for (path, previous, ..) in &writes {
            if previous
                .as_ref()
                .is_some_and(|p| p.fields.get("locked") == Some(&json!(true)))
            {
                let message = format!(
                    "{} is locked (locked: true in its frontmatter)",
                    root.join(path).display()
                );
                return Err(Failure::new("locked", message).with(json!({"reason": "note"})));
            }
        }
        let now = crate::receipts::write::note_time(crate::shared::state::now_ms())
            .ok_or_else(|| Failure::internal("the time does not read"))?;
        for (path, previous, fields, body, title) in &writes {
            let file: PathBuf = root.join(path);
            let created = previous
                .as_ref()
                .and_then(|p| p.fields.get("created").cloned())
                .unwrap_or(json!(now));
            let mut stamped = Map::from_iter([
                ("created".to_owned(), created),
                ("updated".to_owned(), json!(now)),
                ("source".to_owned(), json!("mesa")),
            ]);
            stamped.extend(own(fields));
            let unwritten =
                || Failure::internal(format!("{} could not be written", file.display()));
            let yaml = crate::shared::formats::yaml::write(
                &crate::shared::formats::js_json::as_js(&Value::Object(stamped)),
                None,
            );
            std::fs::create_dir_all(file.parent().ok_or_else(unwritten)?)
                .map_err(|_| unwritten())?;
            crate::shared::state::write_atomic(
                &file,
                format!("---\n{yaml}---\n{body}").as_bytes(),
                0o666,
            )
            .ok_or_else(unwritten)?;
            if previous.is_none() && *path != hub_path {
                crate::vault::save::add_to_index(
                    root,
                    &wikilink(path),
                    &crate::shared::text::one_line::one_line(title),
                )
                .ok_or_else(unwritten)?;
            }
        }
        Ok(())
    });
    match landed {
        Some(Ok(done)) => done,
        _ => Err(busy()),
    }
}

/// `writeNotes` for `snaps`: planned, one import-notes run on `project` (with `agent` when
/// given, approved by `yes`, the automation kept on its record), its notes landed. A run that
/// fails, or whose output does not land, changes no note and says why.
pub fn write_notes(
    call: &crate::cli::dispatch::Call,
    vault: &str,
    project: &str,
    snaps: &[Snap],
    agent: Option<&str>,
    yes: bool,
    automation: Option<Value>,
) -> Option<Batch> {
    let (planned, locked) = plan(vault, project, snaps)?;
    if planned.is_empty() {
        return Some(Batch {
            notes: json!({"ok": true}),
            written: Vec::new(),
            locked,
        });
    }
    let args: Vec<String> = planned
        .iter()
        .map(|(s, p)| format!("{}={p}", s.snapshot))
        .collect();
    let input = crate::sessions::run::skill::RunInput {
        skill: SKILL,
        project: Some(project),
        session: None,
        agent,
        args: &args,
        input: None,
        code: None,
        model: None,
        flags: false,
        yes,
        automation,
        detached: false,
    };
    let config = crate::profile::config::open(call)?.ok()?;
    let mut session = None;
    let outcome = match crate::sessions::run::skill::run_text(call, config, &input, &|_| Some(()))?
    {
        Err(failure) => Err(failure),
        Ok(done) => {
            session = done.get("session").cloned();
            if done.get("ok") != Some(&json!(true)) {
                let reason = done.get("reason").and_then(Value::as_str);
                Err(Failure::internal(reason.map_or_else(
                    || format!("the {SKILL} run failed"),
                    str::to_owned,
                )))
            } else {
                let output = done
                    .get("output")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                bodies(output, &planned).and_then(|b| land(vault, project, &planned, &b))
            }
        }
    };
    let mut notes = json!({"ok": outcome.is_ok()});
    if let Some(session) = session {
        notes["session"] = session;
    }
    let written = match outcome {
        Ok(()) => planned
            .iter()
            .map(|(s, p)| (s.url.clone(), p.clone()))
            .collect(),
        Err(failure) => {
            notes["reason"] = json!(failure.message);
            Vec::new()
        }
    };
    Some(Batch {
        notes,
        written,
        locked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(title: &str) -> Snap {
        Snap {
            source: "jira".into(),
            id: "LC-1".into(),
            title: title.into(),
            url: "https://x.test/LC-1".into(),
            snapshot: "raw/jira/LC-1/2026-01-01T1000.md".into(),
        }
    }

    #[test]
    fn reads_each_note_after_its_line() {
        let s = snap("Tide");
        let planned = vec![(&s, "wiki/notes/tide.md".to_owned())];
        let out = "intro\n<!-- note: wiki/notes/tide.md -->\n# Tide\n\nbody\n";
        assert_eq!(
            bodies(out, &planned).unwrap(),
            vec![("wiki/notes/tide.md".to_owned(), "# Tide\n\nbody".to_owned())]
        );
        let none = bodies("nothing", &planned).unwrap_err();
        assert_eq!(
            none.message,
            "the import-notes run returned no note for wiki/notes/tide.md"
        );
    }

    #[test]
    fn links_new_notes_from_the_hubs_imported_block() {
        let s = snap("Tide\nalarm");
        let planned = vec![(&s, "wiki/notes/tide.md".to_owned())];
        assert_eq!(
            with_imported("# reef\n", &planned, "projects/reef.md").unwrap(),
            "# reef\n\n<!-- keep -->\n## Imported\n\n- [[wiki/notes/tide]]: Tide alarm\n<!-- keep -->\n"
        );
        let grown = "# reef\n\n<!-- keep -->\n## Imported\n\n- [[a]]: A\n<!-- keep -->\n";
        assert_eq!(
            with_imported(grown, &planned, "projects/reef.md").unwrap(),
            "# reef\n\n<!-- keep -->\n## Imported\n\n- [[a]]: A\n- [[wiki/notes/tide]]: Tide alarm\n<!-- keep -->\n"
        );
        let linked = "# reef\n[[wiki/notes/tide]]\n";
        assert_eq!(with_imported(linked, &planned, "p").unwrap(), linked);
    }

    #[test]
    fn lands_notes_with_their_keep_blocks_index_and_hub() {
        let vault = std::env::temp_dir().join(format!("import-notes-{}", std::process::id()));
        let v = vault.to_str().unwrap();
        std::fs::create_dir_all(vault.join("wiki/notes")).unwrap();
        let note = "---\ncreated: 2026-01-01T09:00\nupdated: 2026-01-01T09:00\nsource: mesa\ntype: import\nmine: yes\n---\nold\n\n<!-- keep -->\nmine\n<!-- keep -->\n";
        std::fs::write(vault.join("wiki/notes/tide.md"), note).unwrap();
        let s = snap("Tide");
        let planned = vec![
            (&s, "wiki/notes/tide.md".to_owned()),
            (&s, "wiki/notes/new.md".to_owned()),
        ];
        let bodies = vec![
            ("wiki/notes/tide.md".to_owned(), "fresh".to_owned()),
            ("wiki/notes/new.md".to_owned(), "brand new".to_owned()),
        ];
        land(v, "reef", &planned, &bodies).unwrap();
        let tide = std::fs::read_to_string(vault.join("wiki/notes/tide.md")).unwrap();
        assert!(tide.starts_with("---\ncreated: 2026-01-01T09:00\n"));
        assert!(tide.contains("type: import\nmine: yes\nproject: reef\n"));
        assert!(tide.ends_with("---\nfresh\n\n<!-- keep -->\nmine\n<!-- keep -->\n"));
        let index = std::fs::read_to_string(vault.join("index.md")).unwrap();
        assert_eq!(index, "- [[wiki/notes/new]]: Tide\n");
        let hub = std::fs::read_to_string(vault.join("projects/reef.md")).unwrap();
        assert!(
            hub.contains(
                "type: project\nproject: reef\n---\n# reef\n\n<!-- keep -->\n## Imported\n"
            )
        );
        // A locked hub stops it with nothing written.
        std::fs::write(
            vault.join("projects/reef.md"),
            "---\nlocked: true\n---\n# reef\n",
        )
        .unwrap();
        let other = vec![(&s, "wiki/notes/third.md".to_owned())];
        let third = vec![("wiki/notes/third.md".to_owned(), "x".to_owned())];
        assert_eq!(land(v, "reef", &other, &third).unwrap_err().code, "locked");
        assert!(!vault.join("wiki/notes/third.md").exists());
        std::fs::remove_dir_all(&vault).unwrap();
    }
}
