//! `vault save note` and `vault save decision` (vault/mount/session-writes.ts `saveNote` and
//! `saveDecision`): a new note kept in the vault under its lock, its index line, and its one
//! receipt (receipt_write.rs); a note already there updated as `keep` does (its keep blocks
//! kept, the person's refused, the same save again settled). A title past ASCII (its slug folds
//! accents), text from stdin or a file, a session or a Mesa window, a read-only run, and a profile
//! with keys (redaction) go to the original.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, say_data, usage_error};

/// What a save keeps: the note, where, and what its receipt says.
struct Save {
    path: String,
    project: Option<String>,
    frontmatter: Map<String, Value>,
    body: String,
    /// The index line's summary: the title.
    title: String,
    kind_type: &'static str,
    kind: &'static str,
    said: String,
    inputs: Map<String, Value>,
    argv: Vec<String>,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let read_only = std::env::var_os("MESA_VAULT_READ_ONLY").is_some_and(|v| !v.is_empty());
    if read_only || crate::profile::window_id().is_some() || call.values.given("session") {
        return None;
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if !config["keys"].as_object()?.is_empty() {
        return None;
    }
    let vault = config["vault"].as_str()?.to_string();
    let save = match call.name.as_str() {
        "vault save note" => note(call, &vault)?,
        _ => decision(call, &vault)?,
    };
    let save = match save {
        Ok(save) => save,
        Err(code) => return Some(code),
    };
    keep(call, Path::new(&vault), save)
}

/// `required(value, what)`: the text trimmed, or the usage error.
fn required(json: bool, value: Option<&str>, what: &str) -> Result<String, ExitCode> {
    let text = crate::schema::js_trim(value.unwrap_or_default());
    if text.is_empty() {
        return Err(usage_error(json, &format!("a save needs its {what}")));
    }
    Ok(text.to_string())
}

/// `redactWhole` with no key values: the home folder as `~`, also as Claude escapes it in names.
fn redact(text: &str) -> String {
    match std::env::var("HOME").ok().filter(|h| !h.is_empty()) {
        Some(home) => crate::redact::home(text, &home),
        None => text.to_string(),
    }
}

/// The note name of `title` (nameOf), or its usage error.
fn name_of(json: bool, title: &str) -> Result<String, ExitCode> {
    // Callers read ASCII titles only.
    let name = crate::slug::word_slug(title, 80).unwrap_or_default();
    if name.is_empty() {
        let message = format!("the title {title} has no letter or digit to name its note");
        return Err(usage_error(json, &message));
    }
    Ok(name)
}

/// `outOfScope` for a path whose every part that exists is a plain folder (the last a file or
/// nothing): `Err(why)`, `Ok(true)` when a file is there; `None` for a link on the way.
pub(crate) fn scope(vault: &str, path: &str) -> Option<Result<bool, &'static str>> {
    let parts: Vec<&str> = path.split('/').collect();
    if path.starts_with('/') || parts.contains(&"..") {
        return Some(Err("outside the vault"));
    }
    if crate::vault_scope::is_internal(path) {
        return Some(Err("a vault internal"));
    }
    // A part `resolve` would fold (`.`, an empty one) makes the canonical path another.
    if parts.iter().any(|p| p.is_empty() || *p == ".") {
        return None;
    }
    let mut at = Path::new(vault).to_path_buf();
    if !fs::symlink_metadata(&at).ok()?.is_dir() {
        return None;
    }
    for (i, part) in parts.iter().enumerate() {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Err(_) => return Some(Ok(false)),
            Ok(meta) if meta.is_dir() && i + 1 < parts.len() => {}
            Ok(meta) if meta.is_file() && i + 1 == parts.len() => return Some(Ok(true)),
            Ok(_) => return None,
        }
    }
    None
}

/// `itemProject(path)`: `<name>` for `projects/<name>.md` and anything under `projects/<name>/`.
fn item_project(path: &str) -> Option<String> {
    let mut parts = path.split('/');
    if parts.next()? != "projects" {
        return None;
    }
    let name = parts.next().filter(|n| !n.is_empty())?;
    if parts.next().is_some() {
        return Some(name.to_string());
    }
    name.strip_suffix(".md").map(String::from)
}

/// The words of the command line, a long text cut to its first 80 characters (receiptText).
fn shortened(text: &str) -> Option<Vec<String>> {
    Some(crate::receipt_write::receipt_text(text, &[])?.1)
}

/// `saveNote` up to the keep.
fn note(call: &Call, vault: &str) -> Option<Result<Save, ExitCode>> {
    let json = call.json;
    if call.values.given("file") {
        return None;
    }
    // givenText: no --text reads a piped stdin; any text there goes to the original with it.
    let text = match call.values.value("text") {
        Some(text) => Some(text),
        None => match crate::piped::read_stdin() {
            Some(input) if !input.is_empty() => {
                let args: Vec<_> = std::env::args_os().skip(1).collect();
                return Some(Err(crate::original::run_with_stdin(&args, &input)));
            }
            _ => None,
        },
    };
    let title = match required(json, call.values.value("title"), "title") {
        Ok(t) => redact(&crate::daily::one_line(&t)),
        Err(code) => return Some(Err(code)),
    };
    if !title.is_ascii() {
        return None;
    }
    let given = match call.values.value("path") {
        Some(path) => path.to_string(),
        None => {
            let name = match name_of(json, &title) {
                Ok(name) => name,
                Err(code) => return Some(Err(code)),
            };
            // savedNoteName: an older Mesa's name for it, where only that note exists.
            let legacy = crate::slug::truncated(&title, 80);
            let there = |n: &str| scope(vault, &format!("wiki/notes/{n}.md"));
            let pick = if legacy != name && !there(&name)?.ok()? && there(&legacy)?.ok()? {
                legacy
            } else {
                name
            };
            format!("wiki/notes/{pick}.md")
        }
    };
    let path = if given.ends_with(".md") {
        given.clone()
    } else {
        format!("{given}.md")
    };
    if let Err(why) = scope(vault, &path)? {
        return Some(Err(usage_error(
            json,
            &format!("vault path {path} is {why}"),
        )));
    }
    let parts: Vec<&str> = path.split('/').collect();
    let fits =
        (parts[0] == "wiki" && parts.len() >= 2) || (parts[0] == "projects" && parts.len() >= 3);
    if !fits {
        let message = format!("a note goes under wiki/ or projects/<project>/, not {given}");
        return Some(Err(usage_error(json, &message)));
    }
    let in_folder = item_project(&path);
    let flag = call.values.value("project");
    if let (Some(given), Some(folder)) = (flag, &in_folder)
        && given != folder
    {
        let message = format!("{path} is in project {folder}'s folder, not {given}'s");
        return Some(Err(usage_error(json, &message)));
    }
    let project = flag.map(String::from).or(in_folder);
    if let Some(project) = &project
        && let Err(code) = crate::projects::registered(call, project)?
    {
        return Some(Err(code));
    }
    let body = match required(json, text, "note") {
        Ok(body) => redact(&body),
        Err(code) => return Some(Err(code)),
    };
    let heading = if body.starts_with("# ") {
        String::new()
    } else {
        format!("# {title}\n\n")
    };
    let mut frontmatter = Map::new();
    frontmatter.insert("type".into(), json!("note"));
    if let Some(project) = &project {
        frontmatter.insert("project".into(), json!(project));
    }
    let said = match &project {
        Some(p) => format!("Saved note {title} for {p}"),
        None => format!("Saved note {title}"),
    };
    let mut inputs = Map::new();
    inputs.insert("title".into(), json!(title));
    Some(Ok(Save {
        path,
        project,
        frontmatter,
        body: format!("{heading}{body}\n"),
        title,
        kind_type: "action",
        kind: "vault-change",
        said,
        inputs,
        argv: shortened(text?)?,
    }))
}

/// `saveDecision` up to the keep; lookups.rs answered the refusals before it.
fn decision(call: &Call, vault: &str) -> Option<Result<Save, ExitCode>> {
    let json = call.json;
    let project = call.values.value("project")?.to_string();
    if let Err(code) = crate::projects::registered(call, &project)? {
        return Some(Err(code));
    }
    let mut texts = Vec::new();
    for (flag, what) in [
        ("title", "title"),
        ("decision", "decision"),
        ("rationale", "rationale"),
    ] {
        match required(json, call.values.value(flag), what) {
            Ok(text) => texts.push(text),
            Err(code) => return Some(Err(code)),
        }
    }
    let title = redact(&crate::daily::one_line(&texts[0]));
    let (decision, rationale) = (redact(&texts[1]), redact(&texts[2]));
    if !title.is_ascii() {
        return None;
    }
    // probabilitiesOf, then unit(): plain numbers (lookups.rs) from 0 to 1, options as given.
    let mut odds = Map::new();
    let mut probabilities = Map::new();
    for word in call.values.values("probability") {
        let at = word.rfind('=').filter(|at| *at > 0)?;
        if !crate::lookups::plain_number(&word[at + 1..]) || probabilities.contains_key(&word[..at])
        {
            return None;
        }
        let option = redact(&word[..at]);
        // An option JS would order as an array index, or `__proto__`, is the original's.
        if option.bytes().all(|b| b.is_ascii_digit()) || option == "__proto__" {
            return None;
        }
        let p: f64 = word[at + 1..].parse().ok()?;
        if !(0.0..=1.0).contains(&p) {
            return None;
        }
        probabilities.insert(option, crate::yaml::number(p)?);
    }
    if !probabilities.is_empty() {
        odds.insert("probabilities".into(), Value::Object(probabilities));
    }
    if let Some(c) = call.values.value("confidence") {
        if !crate::lookups::plain_number(c) {
            return None;
        }
        let c: f64 = c.parse().ok()?;
        if !(0.0..=1.0).contains(&c) {
            return None;
        }
        odds.insert("confidence".into(), crate::yaml::number(c)?);
    }
    let name = match name_of(json, &title) {
        Ok(name) => name,
        Err(code) => return Some(Err(code)),
    };
    let day = crate::local_time::at(crate::state::now_ms())?.day();
    let body = format!(
        "# {title}\n\n{decision}\n\n## Rationale\n\n{rationale}\n\nProject: [[projects/{project}]]\n"
    );
    // Another decision of the same title and day gets `-2`, `-3`, and on: the note that holds
    // this decision is the one it updates.
    let path = (1..)
        .map(|n| match n {
            1 => format!("wiki/decisions/{day}-{name}.md"),
            n => format!("wiki/decisions/{day}-{name}-{n}.md"),
        })
        .find_map(|path| match existing(Path::new(vault), &path) {
            None => Some(None),
            Some(None) => Some(Some(path)),
            Some(Some((_, there))) => there
                .starts_with(crate::schema::js_trim(&body))
                .then_some(Some(path)),
        })??;
    scope(vault, &path)?.ok()?;
    let mut frontmatter = Map::new();
    frontmatter.insert("type".into(), json!("decision"));
    frontmatter.insert("project".into(), json!(project));
    frontmatter.extend(odds.clone());
    let mut inputs = Map::new();
    inputs.insert("title".into(), json!(title));
    inputs.insert("decision".into(), json!(decision));
    inputs.insert("rationale".into(), json!(rationale));
    inputs.extend(odds);
    Some(Ok(Save {
        path,
        said: format!("Saved decision {title} for {project}"),
        project: Some(project),
        frontmatter,
        body,
        title,
        kind_type: "decision",
        kind: "decision",
        inputs,
        argv: crate::dispatch::argv()?,
    }))
}

/// `keep`: log.md required, then under the vault lock the note at its path prepared
/// (prepareKeep): a note there that is the person's refused, its keep blocks kept. One that says
/// the same writes nothing (settleUnchanged); otherwise it is written (applyKeep: a new one gets
/// its index line) with its one receipt (recordNoteChange).
fn keep(call: &Call, vault: &Path, save: Save) -> Option<ExitCode> {
    let json = call.json;
    if let Err(code) = crate::daily::require_log(json, vault)? {
        return Some(code);
    }
    let profile = crate::profile::name(call)?;
    crate::daily::under_lock(vault, || {
        let file = vault.join(&save.path);
        let previous = existing(vault, &save.path)?;
        if let Some((fields, _)) = &previous
            && let Err(failure) = refuse_foreign(&file, fields)
        {
            return Some(failure.answer(json));
        }
        let before = previous.as_ref().map_or("", |(_, body)| body.as_str());
        let body = match crate::keep_sections::keep_sections(&save.body, before, &save.path) {
            Ok(body) => body,
            Err(failure) => return Some(failure.answer(json)),
        };
        let now = crate::state::now_ms();
        let link = format!("[[{}]]", save.path.strip_suffix(".md")?);
        let mut inputs = save.inputs;
        inputs.insert("target".into(), json!(save.path));
        let action = crate::receipt_write::Action {
            kind_type: save.kind_type,
            kind: save.kind,
            summary: format!("{} in {link}", save.said),
            project: save.project,
            session: None,
            agent: None,
            inputs: Value::Object(inputs),
            outputs: json!({"target": save.path, "link": link}),
            ..Default::default()
        };
        let same = previous
            .as_ref()
            .is_some_and(|(fields, b)| *b == body && own_fields(fields) == save.frontmatter);
        if same {
            // settleUnchanged: the latest receipt's lost log line back, else the entry now.
            if let Some(latest) = crate::receipts::list(vault)?
                .into_iter()
                .find(|r| r.outputs.get("target") == Some(&json!(save.path)))
            {
                crate::receipt_write::restore_log_line(vault, &latest.summary, &latest.path, now)?;
                let data = json!({"path": save.path, "changed": false, "receipt": null});
                return Some(say_data(json, &data, &format!("{} unchanged", save.path)));
            }
            let receipt = crate::receipt_write::write(vault, &profile, &save.argv, action, now)?;
            add_to_index(vault, &link, &save.title)?;
            let data = json!({"path": save.path, "changed": true, "receipt": receipt});
            return Some(say_data(json, &data, &format!("saved {}", save.path)));
        }
        let before = previous.as_ref().map(|(f, _)| f);
        write_note(vault, &save.path, before, save.frontmatter, &body, now)?;
        if previous.is_none() {
            add_to_index(vault, &link, &save.title)?;
        }
        let receipt = crate::receipt_write::write(vault, &profile, &save.argv, action, now)?;
        let data = json!({"path": save.path, "changed": true, "receipt": receipt});
        Some(say_data(json, &data, &format!("saved {}", save.path)))
    })
}

/// `writeNote` of a note whose `previous` frontmatter was read and checked: `created` kept from
/// it, `updated` now, `source: mesa`, then its own `fields`.
pub(crate) fn write_note(
    vault: &Path,
    path: &str,
    previous: Option<&Map<String, Value>>,
    fields: Map<String, Value>,
    body: &str,
    now: i64,
) -> Option<()> {
    let file = vault.join(path);
    let time = crate::receipt_write::note_time(now)?;
    let created = previous
        .and_then(|f| f.get("created").filter(|c| !c.is_null()).cloned())
        .unwrap_or_else(|| json!(time));
    let mut frontmatter = Map::new();
    frontmatter.insert("created".into(), created);
    frontmatter.insert("updated".into(), json!(time));
    frontmatter.insert("source".into(), json!("mesa"));
    frontmatter.extend(own_fields(&fields));
    let yaml = crate::yaml_out::document(&Value::Object(frontmatter), None)?;
    fs::create_dir_all(file.parent()?).ok()?;
    crate::state::write_atomic(&file, format!("---\n{yaml}---\n{body}").as_bytes(), 0o666)
}

/// `existingNote`: the note at `path`, its frontmatter (an object) and body; `Some(None)` when
/// nothing is there, `None` for one the original reads (a link, CRs, YAML yaml.rs leaves).
pub(crate) fn existing(vault: &Path, path: &str) -> Option<Option<(Map<String, Value>, String)>> {
    let file = vault.join(path);
    match fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(None),
        Ok(meta) if meta.is_file() => {}
        _ => return None,
    }
    let text = fs::read_to_string(&file).ok()?;
    let (fields, body) = crate::vault_list::note(&text)?;
    Some(Some((fields.as_object()?.clone(), body.to_string())))
}

/// `refuseLocked`: a note whose frontmatter says `locked: true` is the person's.
pub(crate) fn refuse_locked(file: &Path, fields: &Map<String, Value>) -> Result<(), Failure> {
    if fields.get("locked") == Some(&Value::Bool(true)) {
        let message = format!(
            "{} is locked (locked: true in its frontmatter)",
            file.display()
        );
        return Err(Failure::new("locked", message).with(json!({"reason": "note"})));
    }
    Ok(())
}

/// `refuseForeign`: a locked note, or one Mesa did not write, is the person's.
pub(crate) fn refuse_foreign(file: &Path, fields: &Map<String, Value>) -> Result<(), Failure> {
    refuse_locked(file, fields)?;
    let file = file.display();
    if fields.get("source") != Some(&json!("mesa")) {
        let message = format!("{file} is not a note Mesa wrote (no source: mesa)");
        return Err(Failure::new("locked", message).with(json!({"reason": "not-mesa"})));
    }
    Ok(())
}

/// `ownFields`: the frontmatter writeNote does not manage.
pub(crate) fn own_fields(fields: &Map<String, Value>) -> Map<String, Value> {
    fields
        .iter()
        .filter(|(k, _)| !["created", "updated", "source"].contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// `addToIndex`: `- <link>: <summary>` appended to index.md unless it links the note already.
pub(crate) fn add_to_index(vault: &Path, link: &str, summary: &str) -> Option<()> {
    use std::io::Write;
    let index = vault.join("index.md");
    let text = match fs::read_to_string(&index) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return None,
    };
    if text.contains(link) {
        return Some(());
    }
    let summary: Vec<&str> = summary.split_whitespace().collect();
    let line = format!("- {link}: {}\n", summary.join(" "));
    let line = if !text.is_empty() && !text.ends_with('\n') {
        format!("\n{line}")
    } else {
        line
    };
    fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&index)
        .and_then(|mut f| f.write_all(line.as_bytes()))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_notes_as_word_slug_does() {
        assert_eq!(
            item_project("projects/lantern-cove/x.md").as_deref(),
            Some("lantern-cove")
        );
        assert_eq!(
            item_project("projects/lantern-cove.md").as_deref(),
            Some("lantern-cove")
        );
        assert_eq!(item_project("wiki/x.md"), None);
    }
}
