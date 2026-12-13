//! `vault save note` and `vault save decision` (vault/mount/session-writes.ts `saveNote` and
//! `saveDecision`): a note kept in the vault under its lock, its index line, and its one receipt
//! (receipt_write.rs); a note already there updated as `keep` does (its keep blocks kept, the
//! person's refused, the same save again settled). The text given, on stdin or in a file; for the
//! session given or whose Mesa window this runs in (record_scope.rs); key values redacted.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, usage_error};
use crate::record_scope::{Record, Scope};

/// What a save keeps: the note, where, and what its receipt says.
struct Save {
    path: String,
    scope: Scope,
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
    let json = call.json;
    // The CLI reads what it hands core first: a note's text from stdin, a decision's odds.
    if call.name == "vault save note" {
        let piped = given_text(call);
        if let Err(code) = writable(json) {
            return Some(code);
        }
        return note(call, piped);
    }
    let odds = match odds_of(call) {
        Ok(odds) => odds,
        Err(code) => return Some(code),
    };
    if let Err(code) = writable(json) {
        return Some(code);
    }
    decision(call, odds)
}

/// `writable`: a read-only run's agent saves nothing (VAULT_READ_ONLY_VAR).
pub(crate) fn writable(json: bool) -> Result<(), ExitCode> {
    if std::env::var_os("MESA_VAULT_READ_ONLY").is_some_and(|v| !v.is_empty()) {
        let message =
            "this is a read-only run: its output is landed for it, so it saves nothing itself";
        return Err(usage_error(json, message));
    }
    Ok(())
}

/// The CLI's `givenText`: --text, else stdin when it is no terminal and no --file names one
/// (read whole as UTF-8, an empty one none).
pub(crate) fn given_text(call: &Call) -> Option<String> {
    if let Some(text) = call.values.value("text") {
        return Some(text.to_owned());
    }
    if call.values.given("file") {
        return None;
    }
    let input = crate::piped::read_stdin()?;
    Some(String::from_utf8_lossy(&input).into_owned()).filter(|t| !t.is_empty())
}

/// The scope of a save (session-writes.ts `scope`): as given, or with neither a project nor a
/// session given, the session whose window it runs in, saving its own.
pub(crate) fn save_scope(
    call: &Call,
    project: Option<&str>,
    session: Option<&str>,
) -> Option<Result<Scope, ExitCode>> {
    if project.is_some() || session.is_some() {
        return crate::record_scope::of(call, project, session);
    }
    let own = crate::record_scope::caller(call)?;
    let own = own.as_ref().and_then(|r| r.get("id")?.as_str());
    crate::record_scope::of(call, None, own)
}

/// What a save redacts with: the home folder and the profile's key values.
pub(crate) struct Redactor {
    home: String,
    pub secrets: Vec<String>,
}

impl Redactor {
    pub fn of(config: &Value) -> Self {
        let home = std::env::var("HOME").unwrap_or_default();
        Redactor {
            home,
            secrets: crate::config::secrets(config),
        }
    }
    /// `redactWhole`.
    pub fn whole(&self, text: &str) -> String {
        crate::redact::whole(text, &self.home, &self.secrets)
    }
    /// This invocation's argv, each word's key values redacted as `redactCommand` does.
    pub fn argv(&self) -> Option<Vec<String>> {
        Some(
            crate::dispatch::argv()?
                .iter()
                .map(|w| crate::redact::text(w, &self.secrets))
                .collect(),
        )
    }
}

/// `textOf`: the text given or read from its file, required and redacted, and the argv its
/// receipt keeps (the text cut short) when it was given.
pub(crate) fn text_of(
    call: &Call,
    text: Option<&str>,
    what: &str,
    actor: Option<&Record>,
    r: &Redactor,
) -> Option<Result<(String, Vec<String>), ExitCode>> {
    let json = call.json;
    let file = call.values.value("file");
    if text.is_some() && file.is_some() {
        let message = format!("pass the {what} as text or as a file, not both");
        return Some(Err(usage_error(json, &message)));
    }
    let raw = match file {
        None => text.map(String::from),
        Some(file) => {
            let path = crate::opened::absolute(file)?;
            // fileText: from a window, only a file in that session's own folders.
            if let Some(own) = actor {
                let folders = match crate::record_scope::own_folders(call, own)? {
                    Ok(folders) => folders,
                    Err(code) => return Some(Err(code)),
                };
                let mut ok = false;
                for folder in &folders {
                    ok = ok || crate::skills::inside(&path, folder)?;
                }
                if !ok {
                    let message = format!(
                        "a session reads a {what} file only from its own folder or worktree, not {path}: pass the {what} as text or on stdin"
                    );
                    return Some(Err(usage_error(json, &message)));
                }
            }
            match crate::text_file::read(&path, &format!("{what} file")) {
                Ok(text) => Some(text),
                Err((code, message)) => {
                    return Some(Err(crate::output::fail(json, code, &message)));
                }
            }
        }
    };
    let value = match required(json, raw.as_deref(), what) {
        Ok(value) => r.whole(&value),
        Err(code) => return Some(Err(code)),
    };
    let argv = match text {
        Some(text) => crate::receipt_write::receipt_text(text, &r.secrets)?.1,
        None => r.argv()?,
    };
    Some(Ok((value, argv)))
}

/// `required(value, what)`: the text trimmed, or the usage error.
fn required(json: bool, value: Option<&str>, what: &str) -> Result<String, ExitCode> {
    let text = crate::schema::js_trim(value.unwrap_or_default());
    if text.is_empty() {
        return Err(usage_error(json, &format!("a save needs its {what}")));
    }
    Ok(text.to_string())
}

/// The note name of `title` (nameOf), or its usage error.
fn name_of(json: bool, title: &str) -> Result<String, ExitCode> {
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
pub(crate) fn item_project(path: &str) -> Option<String> {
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

/// The profile's config, or the answer that it does not open.
fn opened(call: &Call) -> Option<Result<Value, ExitCode>> {
    crate::config::open(call)
}

/// `saveNote` up to the keep.
fn note(call: &Call, piped: Option<String>) -> Option<ExitCode> {
    let json = call.json;
    let title = match required(json, call.values.value("title"), "title") {
        Ok(t) => t,
        Err(code) => return Some(code),
    };
    let config = match opened(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let r = Redactor::of(&config);
    let vault = config["vault"].as_str()?.to_string();
    let vault = vault.as_str();
    let title = r.whole(&crate::daily::one_line(&title));
    let given = match call.values.value("path") {
        Some(path) => path.to_string(),
        None => {
            let name = match name_of(json, &title) {
                Ok(name) => name,
                Err(code) => return Some(code),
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
        return Some(usage_error(json, &format!("vault path {path} is {why}")));
    }
    let parts: Vec<&str> = path.split('/').collect();
    let fits =
        (parts[0] == "wiki" && parts.len() >= 2) || (parts[0] == "projects" && parts.len() >= 3);
    if !fits {
        let message = format!("a note goes under wiki/ or projects/<project>/, not {given}");
        return Some(usage_error(json, &message));
    }
    let in_folder = item_project(&path);
    let flag = call.values.value("project");
    if let (Some(given), Some(folder)) = (flag.filter(|f| !f.is_empty()), &in_folder)
        && given != folder
    {
        let message = format!("{path} is in project {folder}'s folder, not {given}'s");
        return Some(usage_error(json, &message));
    }
    let whom = match save_scope(
        call,
        flag.or(in_folder.as_deref()),
        call.values.value("session"),
    )? {
        Ok(whom) => whom,
        Err(code) => return Some(code),
    };
    let (body, argv) = match text_of(call, piped.as_deref(), "note", whom.actor.as_ref(), &r)? {
        Ok(text) => text,
        Err(code) => return Some(code),
    };
    let heading = if body.starts_with("# ") {
        String::new()
    } else {
        format!("# {title}\n\n")
    };
    let mut frontmatter = Map::new();
    frontmatter.insert("type".into(), json!("note"));
    if let Some(project) = &whom.project {
        frontmatter.insert("project".into(), json!(project));
    }
    if let Some(session) = whom.session_id() {
        frontmatter.insert("session".into(), json!(session));
    }
    let said = match &whom.project {
        Some(p) => format!("Saved note {title} for {p}"),
        None => format!("Saved note {title}"),
    };
    let mut inputs = Map::new();
    inputs.insert("title".into(), json!(title));
    keep(
        call,
        Path::new(vault),
        Save {
            path,
            scope: whom,
            frontmatter,
            body: format!("{heading}{body}\n"),
            title,
            kind_type: "action",
            kind: "vault-change",
            said,
            inputs,
            argv,
        },
    )
}

/// Faro's odds as the CLI reads them: each option's probability in JavaScript's key order, and the
/// confidence.
type Odds = (Map<String, Value>, Option<f64>);

/// The CLI's `decimal(value, name)`: `Number(value)`, finite and not blank.
fn decimal(json: bool, value: &str, name: &str) -> Result<f64, ExitCode> {
    let n = crate::js_json::number_of(value);
    if crate::schema::js_trim(value).is_empty() || !n.is_finite() {
        return Err(usage_error(
            json,
            &format!("{name} must be a number, not {value}"),
        ));
    }
    Ok(n)
}

/// `probabilitiesOf` then `decimal(--confidence)`, as the CLI reads them before the save.
fn odds_of(call: &Call) -> Result<Odds, ExitCode> {
    let json = call.json;
    let mut probabilities = Map::new();
    for word in call.values.values("probability") {
        let Some(at) = word.rfind('=').filter(|at| *at > 0) else {
            let message = format!("--probability takes <option>=<p>, not {word}");
            return Err(usage_error(json, &message));
        };
        let option = &word[..at];
        if probabilities.contains_key(option) {
            return Err(usage_error(
                json,
                &format!("--probability names {option} twice"),
            ));
        }
        let p = decimal(json, &word[at + 1..], &format!("--probability {option}"))?;
        // `probabilities.__proto__ = p` sets no option.
        if option != "__proto__" {
            probabilities.insert(option.to_owned(), crate::js_json::number(p));
        }
    }
    let confidence = match call.values.value("confidence") {
        Some(c) => Some(decimal(json, c, "--confidence")?),
        None => None,
    };
    Ok((crate::js_json::object_order(probabilities), confidence))
}

/// `unit(value, what)`: a number from 0 to 1, or its usage error.
fn unit(json: bool, value: f64, what: &str) -> Result<f64, ExitCode> {
    if !(0.0..=1.0).contains(&value) {
        let shown = crate::js_json::number_text(value);
        return Err(usage_error(
            json,
            &format!("{what} must be from 0 to 1, not {shown}"),
        ));
    }
    Ok(value)
}

/// `saveDecision` up to the keep.
fn decision(call: &Call, (given, confidence): Odds) -> Option<ExitCode> {
    let json = call.json;
    let whom = match save_scope(
        call,
        call.values.value("project"),
        call.values.value("session"),
    )? {
        Ok(whom) => whom,
        Err(code) => return Some(code),
    };
    let Some(project) = whom.project.clone() else {
        let message = "pass --project, or save it from a session on a project; General has none";
        return Some(usage_error(json, message));
    };
    let mut texts = Vec::new();
    for what in ["title", "decision", "rationale"] {
        match required(json, call.values.value(what), what) {
            Ok(text) => texts.push(text),
            Err(code) => return Some(code),
        }
    }
    let config = match opened(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let r = Redactor::of(&config);
    let vault = config["vault"].as_str()?.to_string();
    let title = r.whole(&crate::daily::one_line(&texts[0]));
    let (decision, rationale) = (r.whole(&texts[1]), r.whole(&texts[2]));
    let mut probabilities = Map::new();
    for (option, p) in given {
        let p = p.as_f64()?;
        if let Err(code) = unit(json, p, &format!("the probability of {option}")) {
            return Some(code);
        }
        probabilities.insert(r.whole(&option), crate::yaml::number(p)?);
    }
    let mut odds = Map::new();
    if !probabilities.is_empty() {
        let probabilities = crate::js_json::object_order(probabilities);
        odds.insert("probabilities".into(), Value::Object(probabilities));
    }
    if let Some(c) = confidence {
        if let Err(code) = unit(json, c, "the confidence") {
            return Some(code);
        }
        odds.insert("confidence".into(), crate::yaml::number(c)?);
    }
    let name = match name_of(json, &title) {
        Ok(name) => name,
        Err(code) => return Some(code),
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
        .find_map(|path| match existing(Path::new(&vault), &path) {
            None => Some(None),
            Some(None) => Some(Some(path)),
            Some(Some((_, there))) => there
                .starts_with(crate::schema::js_trim(&body))
                .then_some(Some(path)),
        })??;
    scope(&vault, &path)?.ok()?;
    let mut frontmatter = Map::new();
    frontmatter.insert("type".into(), json!("decision"));
    frontmatter.insert("project".into(), json!(project));
    if let Some(session) = whom.session_id() {
        frontmatter.insert("session".into(), json!(session));
    }
    frontmatter.extend(odds.clone());
    let mut inputs = Map::new();
    inputs.insert("title".into(), json!(title));
    inputs.insert("decision".into(), json!(decision));
    inputs.insert("rationale".into(), json!(rationale));
    inputs.extend(odds);
    keep(
        call,
        Path::new(&vault),
        Save {
            path,
            said: format!("Saved decision {title} for {project}"),
            scope: whom,
            frontmatter,
            body,
            title,
            kind_type: "decision",
            kind: "decision",
            inputs,
            argv: r.argv()?,
        },
    )
}

/// A note change's one receipt (recordNoteChange) under the vault lock: `{id, path}` and no
/// warning, or null and the recorder's warning when the vault takes no Mesa writes.
pub(crate) fn record_change(
    vault: &Path,
    profile: &str,
    argv: &[String],
    action: crate::receipt_write::Action,
    now: i64,
) -> Option<(Value, Option<String>)> {
    if !crate::receipt_write::accepts_mesa_writes(vault)? {
        let warning = format!(
            "no receipt: {} is not a vault; run mesa vault init",
            vault.display()
        );
        return Some((Value::Null, Some(warning)));
    }
    Some((
        crate::receipt_write::write(vault, profile, argv, action, now)?,
        None,
    ))
}

/// `savedOutput`: where it landed and whether it changed, with its receipt and warning.
pub(crate) fn saved(
    json: bool,
    path: &str,
    recorded: (Value, Option<String>),
    changed: bool,
) -> ExitCode {
    let text = if changed {
        format!("saved {path}")
    } else {
        format!("{path} unchanged")
    };
    let data = json!({"path": path, "changed": changed});
    crate::receipt_write::recorded(json, data, &text, recorded)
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
            session: save.scope.session_id(),
            agent: save.scope.agent(),
            actor: save.scope.actor_id(),
            project: save.scope.project,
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
                return Some(saved(json, &save.path, (Value::Null, None), false));
            }
            let recorded = record_change(vault, &profile, &save.argv, action, now)?;
            add_to_index(vault, &link, &save.title)?;
            return Some(saved(json, &save.path, recorded, true));
        }
        let before = previous.as_ref().map(|(f, _)| f);
        write_note(vault, &save.path, before, save.frontmatter, &body, now)?;
        if previous.is_none() {
            add_to_index(vault, &link, &save.title)?;
        }
        let recorded = record_change(vault, &profile, &save.argv, action, now)?;
        Some(saved(json, &save.path, recorded, true))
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
