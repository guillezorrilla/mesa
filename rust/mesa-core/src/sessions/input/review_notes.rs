//! sessions/input/review-notes.ts and the notes half of service/input.ts: a session's review
//! notes (drafts on exact lines of its diff, kept in review-notes/<session>.json) listed against
//! the checkout its agent works in now, added, edited, removed, cleared once sent, and sent as one
//! prompt through sendReview (sessions/input/review_send.rs). A send to a new session (`--to new`) starts one
//! through the original's start owner and is left to it.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::sessions::window::tmux::Failed;
use crate::shared::state::Change;

const SCOPES: [&str; 3] = ["branch", "working", "staged"];
/// The schema's keys, in its order: zod writes a note in it.
const KEYS: [&str; 11] = [
    "id", "path", "line", "end", "scope", "text", "quoted", "blob", "at", "sentAt", "sentTo",
];

/// NEW_SESSION: `--to new` starts a session for the notes.
const NEW_SESSION: &str = "new";

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The `Note` schema: `Some` the note in the schema's order, `None` when it does not pass.
fn note_of(v: &Value) -> Option<Map<String, Value>> {
    let m = v.as_object()?;
    if m.keys().any(|k| !KEYS.contains(&k.as_str())) {
        return None;
    }
    let text = |k: &str, min: usize| m.get(k)?.as_str().filter(|s| s.chars().count() >= min);
    let whole = |k: &str| m.get(k)?.as_u64();
    text("id", 1)?;
    text("path", 1)?;
    whole("line")?;
    whole("end")?;
    SCOPES.contains(&text("scope", 0)?).then_some(())?;
    text("text", 1)?;
    text("quoted", 0)?;
    text("blob", 1)?;
    text("at", 0)?;
    for k in ["sentAt", "sentTo"] {
        if m.contains_key(k) {
            text(k, 0)?;
        }
    }
    Some(
        KEYS.iter()
            .filter_map(|k| Some(((*k).to_owned(), m.get(*k)?.clone())))
            .collect(),
    )
}

/// The `Notes` schema, for its refusal in zod's words.
fn notes_schema() -> crate::shared::formats::schema::S {
    use crate::shared::formats::schema::*;
    let least = |min| S::Text {
        trim: false,
        min,
        max: usize::MAX,
    };
    let note = obj(vec![
        ("id", least(1)),
        ("path", least(1)),
        ("line", int(0.0, f64::MAX)),
        ("end", int(0.0, f64::MAX)),
        ("scope", S::Enum(&SCOPES)),
        ("text", least(1)),
        ("quoted", text()),
        ("blob", least(1)),
        ("at", text()),
        ("sentAt", opt(text())),
        ("sentTo", opt(text())),
    ]);
    obj(vec![("notes", def(list(note), json!([])))])
}

/// The `Notes` file `path`'s notes: none without a file; readJson's invalid_config when they do
/// not pass; `None` when they do not read here.
fn notes_in(path: &Path, file: Option<&Value>) -> Result<Vec<Map<String, Value>>, Failed> {
    let Some(file) = file else {
        return Ok(Vec::new());
    };
    let shown = path.display().to_string();
    let invalid = |issues: &[crate::shared::formats::schema::Issue]| -> Failed {
        crate::shared::formats::schema::invalid_config(&shown, issues).into()
    };
    crate::shared::formats::schema::check(&notes_schema(), Some(file))
        .map_err(|issues| invalid(&issues))?;
    // The schema has checked each note; one note_of still refuses is zod's `Invalid input`.
    file.get("notes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|n| note_of(n).ok_or_else(|| invalid(&[])))
        .collect()
}

fn s<'a>(n: &'a Map<String, Value>, k: &str) -> &'a str {
    n.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// `n.sentAt` read as JavaScript does: a sent note has a non-empty one.
fn is_sent(n: &Map<String, Value>) -> bool {
    !s(n, "sentAt").is_empty()
}

fn u(n: &Map<String, Value>, k: &str) -> u64 {
    n.get(k).and_then(Value::as_u64).unwrap_or_default()
}

/// `linesOf`: one trailing newline dropped, then split.
fn lines_of(text: &str) -> Vec<&str> {
    text.strip_suffix('\n')
        .unwrap_or(text)
        .split('\n')
        .collect()
}

/// `where` in the CLI: the file, or its lines.
fn place(n: &Map<String, Value>) -> String {
    let (line, end) = (u(n, "line"), u(n, "end"));
    match line {
        0 => s(n, "path").to_owned(),
        _ if end > line => format!("{}:{line}-{end}", s(n, "path")),
        _ => format!("{}:{line}", s(n, "path")),
    }
}

/// A file as a scope holds it: its text and Git blob.
type NoteFile = (String, String);

/// `reviewNotes` for one session: where its agent works, its notes file, and the checkout read
/// once.
struct Notes<'a> {
    call: &'a Call,
    id: String,
    found: Map<String, Value>,
    project: String,
    folder: Option<String>,
    file: PathBuf,
    checkout: Option<Result<String, Failed>>,
}

impl<'a> Notes<'a> {
    /// `notesAt`: workingFolder of session `id`, or its refusal printed.
    fn at(call: &'a Call, id: &str) -> Option<Result<Self, ExitCode>> {
        let dir = crate::profile::context::path_of(call, "sessions");
        let (found, project, folder) =
            match crate::sessions::merge::working_folder(Path::new(&dir), id)? {
                Ok(w) => w,
                Err(failed) => return Some(Err(failed.print(call.json))),
            };
        let file = Path::new(&crate::profile::context::path_of(call, "reviewNotes"))
            .join(format!("{id}.json"));
        Some(Ok(Self {
            call,
            id: id.to_owned(),
            found: found.as_object().cloned().unwrap_or_default(),
            project,
            folder,
            file,
            checkout: None,
        }))
    }

    /// `deps.checkout()`: resolveCheckout after ctx.open(), read once.
    fn checkout(&mut self) -> Result<String, Failed> {
        let (call, project, folder) = (self.call, &self.project, self.folder.as_deref());
        let resolved = self.checkout.get_or_insert_with(|| {
            let config = crate::profile::context::path_of(call, "config");
            match crate::profile::config::read(Path::new(&config)) {
                Ok(Some(_)) => {}
                Ok(None) => {
                    let message = crate::profile::config::not_found(Path::new(&config));
                    return Err(Failed::new("not_found", message));
                }
                Err(failure) => return Err(failure.into()),
            }
            let registry = crate::receipts::record_scope::registry(call)?;
            crate::git::command::resolve_checkout(&registry, project, folder)
        });
        match resolved {
            Ok(c) => Ok(c.clone()),
            Err(f) => Err(Failed::new(f.code, f.message.clone())),
        }
    }

    /// `readNoteFile`: `path` as `scope` holds it, `Ok(None)` when it is not there.
    fn read(&mut self, scope: &str, path: &str) -> Option<Result<Option<NoteFile>, Failed>> {
        let checkout = match self.checkout() {
            Ok(c) => c,
            Err(f) => return Some(Err(f)),
        };
        let why = format!("cannot read {path} from Git");
        let git = |args: &[&str]| crate::git::command::must(&checkout, args, &why, 60);
        if scope == "staged" {
            let spec = match git_path::port::literal_path(path.to_owned()) {
                Ok(spec) => spec,
                Err(m) => return Some(Err(Failed::new("usage", m))),
            };
            let listed = match git(&["ls-files", "--stage", "-z", "--", &spec]) {
                Ok(out) => out,
                Err(f) => return Some(Err(f)),
            };
            let Some(blob) =
                crate::sessions::input::change_review::index_blob(&listed).map(str::to_owned)
            else {
                return Some(Ok(None));
            };
            let text = match git(&["cat-file", "blob", &blob]) {
                Ok(out) => out,
                Err(f) => return Some(Err(f)),
            };
            // textOf
            if text.len() > 64 << 10 {
                let m = format!("{path} exceeds the 64 KiB editor limit");
                return Some(Err(Failed::new("usage", m)));
            }
            if text.contains('\0') {
                return Some(Err(Failed::new("usage", format!("{path} is binary"))));
            }
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned();
            return Some(Ok(Some((text, blob))));
        }
        let text = match crate::projects::files::read(json!({"path": checkout}), path, None)? {
            Ok(file) => file["text"].as_str().unwrap_or_default().to_owned(),
            Err(("not_found", _)) => return Some(Ok(None)),
            Err((code, m)) => return Some(Err(Failed::new(code, m))),
        };
        let relative = match git_path::port::relative_file_path(path.to_owned()) {
            Ok(r) => r,
            Err(m) => return Some(Err(Failed::new("usage", m))),
        };
        Some(match git(&["hash-object", "--", &relative]) {
            Ok(out) => Ok(Some((
                text,
                crate::shared::formats::schema::js_trim(&out).to_owned(),
            ))),
            Err(f) => Err(f),
        })
    }

    /// The notes file as it reads now (readJson): readFileSync's error, or invalid_config for
    /// text that is not JSON.
    fn notes(&self) -> Result<Vec<Map<String, Value>>, Failed> {
        match crate::shared::state::read_json(&self.file) {
            Some(read) => notes_in(&self.file, read.as_ref()),
            None => {
                crate::shared::state::read_text(&self.file)?;
                let message = format!("{}: review notes is not valid JSON", self.file.display());
                Err(Failed::new("invalid_config", message))
            }
        }
    }

    /// `changeJson` of the notes: `f` gets them and gives the next, or `Err` to write nothing.
    fn change(
        &self,
        f: impl FnOnce(Vec<Map<String, Value>>) -> Result<Vec<Map<String, Value>>, Failed>,
    ) -> Option<Result<Vec<Map<String, Value>>, Failed>> {
        crate::shared::state::change_json(&self.file, |current| {
            let notes = match notes_in(&self.file, current) {
                Ok(notes) => notes,
                Err(failed) => return Change::Fail(failed),
            };
            match f(notes) {
                Ok(next) => {
                    let next: Option<Vec<_>> = next
                        .iter()
                        .map(|n| note_of(&Value::Object(n.clone())))
                        .collect();
                    let Some(next) = next else {
                        return Change::Original;
                    };
                    let value = json!({"notes": next});
                    Change::Next(value, next)
                }
                Err(failed) => Change::Fail(failed),
            }
        })
    }

    fn must_have(&self, notes: &[Map<String, Value>], note: &str) -> Result<(), Failed> {
        if notes.iter().any(|n| s(n, "id") == note) {
            return Ok(());
        }
        let m = format!("session {} has no review note {note}", self.id);
        Err(Failed::new("not_found", m))
    }

    /// `list`: each note placed against its file now; a file that does not read leaves it stale.
    fn list(&mut self) -> Option<Result<Vec<Map<String, Value>>, Failed>> {
        let notes = match self.notes() {
            Ok(notes) => notes,
            Err(failed) => return Some(Err(failed)),
        };
        let mut reads: Vec<(String, String, Option<NoteFile>)> = Vec::new();
        let mut listed = Vec::new();
        for note in notes {
            let (scope, path) = (s(&note, "scope").to_owned(), s(&note, "path").to_owned());
            if !reads.iter().any(|(sc, p, _)| *sc == scope && *p == path) {
                let file = self.read(&scope, &path)?.ok().flatten();
                reads.push((scope.clone(), path.clone(), file));
            }
            let file = reads
                .iter()
                .find(|(sc, p, _)| *sc == scope && *p == path)
                .and_then(|(_, _, f)| f.as_ref());
            listed.push(placed(note, file));
        }
        Some(Ok(listed))
    }

    /// `next`: the unsent notes ready, the sent ones still open (quoting their lines now), and
    /// the stale unsent ones' ids, of every file or `path`'s.
    fn next(&mut self, path: Option<&str>) -> Option<Result<Next, Failed>> {
        let listed = match self.list()? {
            Ok(listed) => listed,
            Err(failed) => return Some(Err(failed)),
        };
        let listed: Vec<_> = listed
            .into_iter()
            .filter(|n| path.is_none_or(|p| s(n, "path") == p))
            .collect();
        let going = |n: &Map<String, Value>| is_sent(n) || n["stale"] == false;
        let stale = listed
            .iter()
            .filter(|n| !going(n))
            .map(|n| s(n, "id").to_owned())
            .collect();
        let ready = listed
            .iter()
            .filter(|n| going(n) && !is_sent(n))
            .cloned()
            .collect();
        let mut open = Vec::new();
        for n in listed.iter().filter(|n| is_sent(n)) {
            let mut n = n.clone();
            let found = if n["stale"] == true && u(&n, "line") > 0 {
                self.read(s(&n, "scope"), s(&n, "path"))?.ok().flatten()
            } else {
                None
            };
            // A note with no file read now keeps the quote it was written with.
            if let Some((text, _)) = found {
                let lines = lines_of(&text);
                let (line, end) = (u(&n, "line") as usize, u(&n, "end") as usize);
                if end <= lines.len() {
                    n.insert("quoted".into(), json!(lines[line - 1..end].join("\n")));
                }
            }
            open.push(n);
        }
        Some(Ok(Next { ready, open, stale }))
    }
}

struct Next {
    ready: Vec<Map<String, Value>>,
    open: Vec<Map<String, Value>>,
    stale: Vec<String>,
}

/// `placed`: where a note's quote is in `file` now, with `stale` when it is gone.
fn placed(mut note: Map<String, Value>, file: Option<&NoteFile>) -> Map<String, Value> {
    let stale = match file {
        None => true,
        Some((_, blob)) if u(&note, "line") == 0 || blob == s(&note, "blob") => false,
        Some((text, _)) => {
            let lines = lines_of(text);
            let (line, end) = (u(&note, "line") as usize, u(&note, "end") as usize);
            let span = (end + 1).saturating_sub(line);
            let quoted = s(&note, "quoted").to_owned();
            let at = |start: usize| {
                let to = (start + span).min(lines.len());
                lines
                    .get(start.min(lines.len())..to)
                    .map(|l| l.join("\n"))
                    .as_deref()
                    == Some(quoted.as_str())
            };
            if at(line - 1) {
                false
            } else if crate::shared::formats::schema::js_trim(&quoted).is_empty() {
                true
            } else {
                let found: Vec<usize> = (0..lines.len()).filter(|&i| at(i)).collect();
                if let [start] = found[..] {
                    note.insert("line".into(), json!(start + 1));
                    note.insert("end".into(), json!(start + span));
                    false
                } else {
                    true
                }
            }
        }
    };
    note.insert("stale".into(), json!(stale));
    note
}

/// `checkedText`.
fn checked_text(text: &str) -> Result<(), Failed> {
    if crate::shared::formats::schema::js_trim(text).is_empty()
        || text.contains('\0')
        || text.len() > 4 << 10
    {
        return Err(Failed::new(
            "usage",
            "a note must be 1-4096 bytes and contain no NUL",
        ));
    }
    Ok(())
}

/// Every `mesa review notes` subcommand, past the session lookup.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let mut notes = match Notes::at(call, id)? {
        Ok(notes) => notes,
        Err(code) => return Some(code),
    };
    let done = |r: Result<(Value, String), Failed>| {
        Some(match r {
            Ok((data, text)) => say_data(json, &data, &text),
            Err(failed) => failed.print(json),
        })
    };
    match call.name.as_str() {
        "review notes" => {
            let listed = match notes.list()? {
                Ok(listed) => listed,
                Err(failed) => return done(Err(failed)),
            };
            let lines: Vec<String> = listed
                .iter()
                .map(|n| {
                    let mut line = format!("{} {}", s(n, "id"), place(n));
                    if n["stale"] == true {
                        line.push_str(" (stale)");
                    }
                    if is_sent(n) {
                        match n
                            .get("sentTo")
                            .and_then(Value::as_str)
                            .filter(|t| !t.is_empty())
                        {
                            Some(to) => line.push_str(&format!(" (sent to {to})")),
                            None => line.push_str(" (sent)"),
                        }
                    }
                    format!(
                        "{line} {}",
                        s(n, "text").split('\n').next().unwrap_or_default()
                    )
                })
                .collect();
            let text = if lines.is_empty() {
                "No review notes".to_owned()
            } else {
                lines.join("\n")
            };
            let data = Value::Array(listed.into_iter().map(Value::Object).collect());
            Some(say_data(json, &data, &text))
        }
        "review notes add" => done(add(call, &mut notes)?),
        "review notes edit" => {
            // --text is required: the prelude has refused a call without it.
            let (note, text) = (
                call.arg("id"),
                call.values.value("text").unwrap_or_default(),
            );
            if let Err(f) = checked_text(text) {
                return done(Err(f));
            }
            let changed = notes.change(|list| {
                notes.must_have(&list, note)?;
                Ok(list
                    .into_iter()
                    .map(|mut n| {
                        if s(&n, "id") == note {
                            n.remove("sentAt");
                            n.remove("sentTo");
                            n.insert("text".into(), json!(text));
                        }
                        n
                    })
                    .collect())
            })?;
            done(changed.map(|list| {
                let n = list.into_iter().find(|n| s(n, "id") == note);
                (
                    Value::Object(n.unwrap_or_default()),
                    format!("Edited {note}"),
                )
            }))
        }
        "review notes remove" | "review notes resolve" => {
            let note = call.arg("id");
            let changed = notes.change(|list| {
                notes.must_have(&list, note)?;
                Ok(list.into_iter().filter(|n| s(n, "id") != note).collect())
            })?;
            let verb = if call.name.ends_with("remove") {
                "Removed"
            } else {
                "Resolved"
            };
            done(changed.map(|_| (json!({"id": note}), format!("{verb} {note}"))))
        }
        "review notes clear" => {
            let listed = match notes.list()? {
                Ok(listed) => listed,
                Err(failed) => return done(Err(failed)),
            };
            let done_notes: Vec<(String, String)> = listed
                .iter()
                .filter(|n| is_sent(n) && n["stale"] == false)
                .map(|n| (s(n, "id").to_owned(), s(n, "sentAt").to_owned()))
                .collect();
            let mut removed = Vec::new();
            let changed = notes.change(|list| {
                Ok(list
                    .into_iter()
                    .filter(|n| {
                        let gone = n.contains_key("sentAt")
                            && done_notes
                                .iter()
                                .any(|(i, at)| i == s(n, "id") && at == s(n, "sentAt"));
                        if gone {
                            removed.push(s(n, "id").to_owned());
                        }
                        !gone
                    })
                    .collect())
            })?;
            let text = format!(
                "Cleared {}",
                crate::impact::report::counted(removed.len(), "sent note")
            );
            done(changed.map(|_| (json!({"removed": removed}), text)))
        }
        // review notes send, the last command that comes here.
        _ => send(call, &mut notes),
    }
}

/// `notes.add`: a note on exact lines of `--path`, quoting them as they read now.
fn add(call: &Call, notes: &mut Notes) -> Option<Result<(Value, String), Failed>> {
    let usage = |m: &str| Some(Err(Failed::new("usage", m)));
    let scope = call
        .values
        .value("scope")
        .filter(|s| !s.is_empty())
        .unwrap_or("branch");
    if !SCOPES.contains(&scope) {
        return usage("scope must be one of branch, working, staged");
    }
    let path = call.values.value("path")?;
    if path.is_empty() {
        return usage("a note needs a file path");
    }
    // Digits only (cli/checks.rs); past 2^53 they are not safe integers.
    let whole = |v: &str| v.parse::<u64>().ok().filter(|n| *n < 1 << 53);
    let line = whole(call.values.value("line")?);
    let end = match call.values.value("end") {
        Some(e) => whole(e),
        None => line,
    };
    let (Some(line), Some(end)) = (line, end) else {
        return usage("line and end must be whole numbers, line 0 for the file");
    };
    if if line == 0 { end != 0 } else { end < line } {
        return usage("end must be at or after line, and absent on a file note");
    }
    let text = call.values.value("text")?;
    if let Err(f) = checked_text(text) {
        return Some(Err(f));
    }
    let (body, blob) = match notes.read(scope, path)? {
        Ok(Some(found)) => found,
        Ok(None) => {
            return Some(Err(Failed::new(
                "usage",
                format!("{path} is not in the {scope} checkout"),
            )));
        }
        Err(f) => return Some(Err(f)),
    };
    let lines = lines_of(&body);
    if end > lines.len() as u64 {
        let m = format!("{path} has {} lines", lines.len());
        return Some(Err(Failed::new("usage", m)));
    }
    let quoted = if line == 0 {
        String::new()
    } else {
        lines[line as usize - 1..end as usize].join("\n")
    };
    if quoted.len() > 8 << 10 {
        return usage("the lines a note quotes must be under 8 KiB");
    }
    let ulid = crate::receipts::write::ulid(crate::shared::state::now_ms())?;
    let note = json!({"id": ulid[ulid.len() - 8..].to_ascii_lowercase(), "path": path,
        "line": line, "end": end, "scope": scope, "text": text, "quoted": quoted, "blob": blob,
        "at": crate::shared::state::now_iso()});
    let n = note.as_object()?.clone();
    let changed = notes.change(|mut list| {
        list.push(n);
        Ok(list)
    })?;
    let text = format!(
        "Noted {} as {}",
        place(note.as_object()?),
        note["id"].as_str()?
    );
    Some(changed.map(|_| (note, text)))
}

/// notes-prompt.ts `fenced`: more backticks than any run inside.
fn fenced(text: &str) -> String {
    let longest = text.split(|c| c != '\x60').map(str::len).max().unwrap_or(0);
    let fence = "\x60".repeat(3.max(longest + 1));
    format!("{fence}\n{text}\n{fence}")
}

/// `notesPrompt` with its source.
fn prompt(ready: &[Map<String, Value>], source: &Value, open: &[Map<String, Value>]) -> String {
    let blocks = |list: &[Map<String, Value>]| -> Vec<String> {
        list.iter()
            .map(|n| {
                let scope = s(n, "scope");
                let mut parts = vec![format!(
                    "File: {}{}",
                    s(n, "path"),
                    if scope == "branch" {
                        String::new()
                    } else {
                        format!(" ({scope})")
                    }
                )];
                if u(n, "line") == 0 {
                    parts.push("Scope: file".into());
                } else {
                    parts.push(format!("Lines: {}-{}", u(n, "line"), u(n, "end")));
                    parts.push(fenced(s(n, "quoted")));
                }
                parts.push(format!("Note: {}", s(n, "text")));
                parts.join("\n")
            })
            .collect()
    };
    let (id, name) = (
        source["id"].as_str().unwrap_or_default(),
        source["name"].as_str().unwrap_or_default(),
    );
    let who = if name == id {
        id.to_owned()
    } else {
        format!("{name} ({id})")
    };
    let branch = source["branch"]
        .as_str()
        .filter(|b| !b.is_empty())
        .map(|b| format!(" on branch {b}"))
        .unwrap_or_default();
    let whose = format!(
        "session {who}'s diff{branch} in {}",
        source["path"].as_str().unwrap_or_default()
    );
    let mut parts = vec![format!(
        "These are the person's review notes on {whose} ({}).",
        ready.len() + open.len()
    )];
    parts.extend(blocks(ready));
    if !open.is_empty() {
        parts.push("Still open from the last round:".into());
        parts.extend(blocks(open));
    }
    parts.join("\n\n")
}

/// `notes.send`: the next batch as one prompt through sendReview to `--to` (default its own),
/// then marked sent to it.
fn send(call: &Call, notes: &mut Notes) -> Option<ExitCode> {
    let json = call.json;
    let id = notes.id.clone();
    let asked = call
        .values
        .value("to")
        .filter(|t| !t.is_empty())
        .unwrap_or(&id)
        .to_owned();
    let next = match notes.next(call.values.value("path").filter(|p| !p.is_empty()))? {
        Ok(next) => next,
        Err(failed) => return Some(failed.print(json)),
    };
    let only = call.values.value("note").filter(|n| !n.is_empty());
    let ready: Vec<_> = next
        .ready
        .into_iter()
        .filter(|n| only.is_none_or(|o| s(n, "id") == o))
        .collect();
    let repeats = if only.is_some() {
        Vec::new()
    } else {
        next.open
    };
    let stale = next.stale;
    let left = if stale.is_empty() {
        String::new()
    } else {
        format!("; left {} stale: {}", stale.len(), stale.join(" "))
    };
    let batch: Vec<_> = ready.iter().chain(&repeats).cloned().collect();
    if batch.is_empty() {
        let data = json!({"to": asked, "sent": [], "stale": stale});
        return Some(say_data(json, &data, &format!("No notes to send{left}")));
    }
    // source(): the checkout, then its branch.
    let path = match notes.checkout() {
        Ok(path) => path,
        Err(f) => return Some(f.print(json)),
    };
    let branch = match notes
        .found
        .get("worktree")
        .and_then(|w| w.get("branch"))
        .and_then(Value::as_str)
    {
        Some(b) => Some(b.to_owned()),
        None => match crate::git::command::current_branch(&path) {
            Ok(b) => b,
            Err(f) => return Some(f.print(json)),
        },
    };
    let source = json!({"id": id, "name": crate::sessions::record::store::label(&notes.found), "branch": branch, "path": path});
    let text = prompt(&ready, &source, &repeats);
    // markSent: a note edited since keeps its new, unsent text; whether the file took it.
    let mark = |notes: &Notes, to: &str| {
        let at = crate::shared::state::now_iso();
        let marked = notes.change(|list| {
            Ok(list
                .into_iter()
                .map(|mut n| {
                    if batch
                        .iter()
                        .any(|b| b["id"] == n["id"] && b["text"] == n["text"])
                    {
                        n.insert("sentAt".into(), json!(at));
                        n.insert("sentTo".into(), json!(to));
                    }
                    n
                })
                .collect())
        });
        matches!(marked, Some(Ok(_)))
    };
    let sent: Vec<String> = batch.iter().map(|n| s(n, "id").to_owned()).collect();
    if asked == NEW_SESSION {
        // A new session in the same checkout, the prompt its goal.
        let config = match crate::profile::config::loaded(call) {
            Ok(config) => config,
            Err(code) => return Some(code),
        };
        let folder = notes.folder.clone();
        let open = crate::sessions::start::open::Open {
            worker: false,
            project: Some(&notes.project),
            general: false,
            agent: None,
            mode: None,
            model: None,
            effort: None,
            view: None,
            goal: Some(text),
            parent: None,
            no_parent: false,
            after: None,
            branch: None,
            base: None,
            background: false,
            with: Vec::new(),
            from: None,
            attach: false,
            checkout: None,
            worktree: None,
            decided: None,
            cwd: folder.as_deref(),
            automation: None,
            review: None,
            bot: None,
            slack: None,
            advisor: None,
            share: None,
        };
        let (to, mut warning) = match crate::sessions::start::open::opened(call, config, &open)? {
            crate::sessions::start::open::Opened::Started(record, _, warning, _) => {
                let id = record.get("id").and_then(Value::as_str).unwrap_or_default();
                (id.to_owned(), warning)
            }
            crate::sessions::start::open::Opened::Refused(failure) => {
                return Some(failure.answer(json));
            }
            crate::sessions::start::open::Opened::Said(code) => return Some(code),
        };
        if !mark(notes, &to) {
            // shortcut: core names its own error here; the words differ, the advice is the same.
            warning = Some(format!(
                "Session {to} has the notes, but they could not be marked sent: Error: the review notes file could not be written. Do not send them again."
            ));
        }
        let mut data = json!({"to": to, "sent": sent, "stale": stale});
        let warned = warning.map(|w| {
            data["warning"] = json!(w);
            format!("\n{w}")
        });
        let text = format!(
            "Sent {} notes to {to}, a new session{left}{}",
            sent.len(),
            warned.unwrap_or_default()
        );
        return Some(say_data(json, &data, &text));
    }
    let keyed: Vec<Value> = batch
        .iter()
        .map(|n| {
            json!([
                n["id"],
                n["path"],
                n["line"],
                n["end"],
                n["scope"],
                n["text"],
                n["quoted"],
                n.get("sentAt").cloned().unwrap_or(Value::Null)
            ])
        })
        .collect();
    let ids: Vec<Value> = batch.iter().map(|n| n["id"].clone()).collect();
    let blobs: Vec<Value> = batch.iter().map(|n| json!([n["id"], n["blob"]])).collect();
    let join = |k: &str| batch.iter().map(|n| s(n, k)).collect::<Vec<_>>().join("\n");
    let checked = json!({
        "id": sha(&crate::shared::formats::js_json::compact(&json!([id, keyed]))),
        "target": asked,
        "source": sha(&text),
        "revision": sha(&crate::shared::formats::js_json::compact(&Value::Array(blobs))),
        "passage": join("quoted"),
        "comment": join("text"),
        "prompt": text,
        "notes": ids,
    });
    if asked != id
        && let Some(code) = crate::sessions::record::lookups::session(call, &asked)
    {
        return Some(code);
    }
    let mut delivery =
        match crate::sessions::input::review_send::delivery(call, &asked, "notes", &checked)? {
            Ok(d) => d,
            Err(code) => return Some(code),
        };
    let data = if delivery["status"] != "delivered" {
        json!({"to": asked, "sent": [], "stale": stale, "delivery": delivery})
    } else {
        if !mark(notes, &asked) {
            // shortcut: core names its own error here; the words differ, the advice is the same.
            delivery["warning"] = json!(
                "Notes were sent, but could not be marked sent: Error: the review notes file could not be written. Do not retry."
            );
        }
        json!({"to": asked, "sent": sent, "stale": stale, "delivery": delivery})
    };
    let what = if sent.is_empty() || delivery["status"] != "delivered" {
        format!(
            "{}: {}",
            delivery["status"].as_str().unwrap_or_default(),
            delivery["reason"].as_str().unwrap_or("nothing marked sent")
        )
    } else {
        let verb = if delivery["already"] == true {
            "Already sent"
        } else {
            "Sent"
        };
        format!("{verb} {} notes to {asked}", sent.len())
    };
    let warning = delivery["warning"]
        .as_str()
        .map(|w| format!("\n{w}"))
        .unwrap_or_default();
    Some(say_data(json, &data, &format!("{what}{left}{warning}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_quote_is_found_once() {
        let note = note_of(
            &json!({"id": "a", "path": "x", "line": 1, "end": 1, "scope": "branch",
            "text": "t", "quoted": "b", "blob": "old", "at": ""}),
        )
        .unwrap_or_default();
        let file = ("a\nb\n".to_owned(), "new".to_owned());
        let n = placed(note.clone(), Some(&file));
        assert_eq!(
            (n["line"].clone(), n["stale"].clone()),
            (json!(2), json!(false))
        );
        let twice = ("b\nx\nb\n".to_owned(), "new".to_owned());
        let mut on_two = note;
        on_two.insert("line".into(), json!(2));
        on_two.insert("end".into(), json!(2));
        assert_eq!(placed(on_two, Some(&twice))["stale"], true);
    }

    #[test]
    fn fences_outgrow_backtick_runs() {
        assert_eq!(fenced("a"), "\x60\x60\x60\na\n\x60\x60\x60");
        assert!(fenced("\x60\x60\x60\x60").starts_with("\x60\x60\x60\x60\x60\n"));
    }
}
