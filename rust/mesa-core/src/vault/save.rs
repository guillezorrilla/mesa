//! `vault save note` and `vault save decision` (vault/mount/session-writes.ts `saveNote` and
//! `saveDecision`): a note kept in the vault under its lock, its index line, and its one receipt
//! (receipts/write.rs); a note already there updated as `keep` does (its keep blocks kept, the
//! person's refused, the same save again settled). The text given, on stdin or in a file; for the
//! session given or whose Mesa window this runs in (receipts/record_scope.rs); key values redacted.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, usage_error};
use crate::receipts::record_scope::{Record, Scope};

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
    /// The earlier decision it replaces.
    supersedes: Option<String>,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // The CLI reads what it hands core first: a note's text from stdin, a decision's odds.
    if call.name == "vault save note" {
        let piped = given_text(call);
        if let Err(code) = writable(json) {
            return Some(code);
        }
        return Some(note(call, piped).unwrap_or_else(|code| code));
    }
    let odds = match odds_of(call) {
        Ok(odds) => odds,
        Err(code) => return Some(code),
    };
    if let Err(code) = writable(json) {
        return Some(code);
    }
    Some(
        decision(call, odds, |_| Ok(()))
            .map(|kept| kept.answer(json))
            .unwrap_or_else(|code| code),
    )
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
    let input = crate::cli::piped::read_stdin()?;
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
        return crate::receipts::record_scope::of(call, project, session);
    }
    let Some(own) = crate::receipts::record_scope::caller(call) else {
        let sessions = crate::profile::context::path_of(call, "sessions");
        let message = format!("the session records in {sessions} could not be read");
        return Some(Err(crate::cli::output::fail(
            call.json, "internal", &message,
        )));
    };
    let own = own.as_ref().and_then(|r| r["id"].as_str());
    crate::receipts::record_scope::of(call, None, own)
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
            secrets: crate::profile::config::secrets(config),
        }
    }
    /// `redactWhole`.
    pub fn whole(&self, text: &str) -> String {
        crate::shared::text::redact::whole(text, &self.home, &self.secrets)
    }
    /// This invocation's argv, each word's key values redacted as `redactCommand` does.
    fn argv(&self) -> Vec<String> {
        crate::cli::dispatch::argv()
            .unwrap_or_default()
            .iter()
            .map(|w| crate::shared::text::redact::text(w, &self.secrets))
            .collect()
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
    Some(text_in(call, text, what, actor, r))
}

fn text_in(
    call: &Call,
    text: Option<&str>,
    what: &str,
    actor: Option<&Record>,
    r: &Redactor,
) -> Result<(String, Vec<String>), ExitCode> {
    let json = call.json;
    let file = call.values.value("file");
    if text.is_some() && file.is_some() {
        let message = format!("pass the {what} as text or as a file, not both");
        return Err(usage_error(json, &message));
    }
    let raw = match file {
        None => text.map(String::from),
        Some(file) => {
            // ctx.absolute: from the working directory.
            let path = crate::sessions::record::opened::absolute(file).ok_or_else(|| {
                crate::cli::output::fail(
                    json,
                    "internal",
                    "the working directory could not be read",
                )
            })?;
            // fileText: from a window, only a file in that session's own folders.
            if let Some(own) = actor {
                let folders =
                    crate::receipts::record_scope::own_folders(call, own).ok_or_else(|| {
                        let message = "the session's folders could not be read";
                        crate::cli::output::fail(json, "internal", message)
                    })??;
                // A folder whose real path does not read holds nothing.
                let ok = folders
                    .iter()
                    .any(|folder| crate::skills::service::inside(&path, folder).unwrap_or(false));
                if !ok {
                    let message = format!(
                        "a session reads a {what} file only from its own folder or worktree, not {path}: pass the {what} as text or on stdin"
                    );
                    return Err(usage_error(json, &message));
                }
            }
            match crate::shared::text_file::read(&path, &format!("{what} file")) {
                Ok(text) => Some(text),
                Err((code, message)) => return Err(crate::cli::output::fail(json, code, &message)),
            }
        }
    };
    let value = r.whole(&required(json, raw.as_deref(), what)?);
    let argv = match text.and_then(|t| crate::receipts::write::receipt_text(t, &r.secrets)) {
        Some((_, argv)) => argv,
        None => r.argv(),
    };
    Ok((value, argv))
}

/// `required(value, what)`: the text trimmed, or the usage error.
fn required(json: bool, value: Option<&str>, what: &str) -> Result<String, ExitCode> {
    let text = crate::shared::formats::schema::js_trim(value.unwrap_or_default());
    if text.is_empty() {
        return Err(usage_error(json, &format!("a save needs its {what}")));
    }
    Ok(text.to_string())
}

/// The note name of `title` (nameOf), or its usage error.
fn name_of(json: bool, title: &str) -> Result<String, ExitCode> {
    let name = crate::shared::text::slug::word_slug(title, 80).unwrap_or_default();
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
    if crate::vault::scope::is_internal(path) {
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

/// `scope`'s answer where it gives none (a link on the way, a part `resolve` folds): the path
/// read as outside the vault.
fn scoped(vault: &str, path: &str) -> Result<bool, &'static str> {
    scope(vault, path).unwrap_or(Err("outside the vault"))
}

/// `saveNote` up to the keep.
fn note(call: &Call, piped: Option<String>) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let title = required(json, call.values.value("title"), "title")?;
    let config = crate::profile::config::loaded(call)?;
    let r = Redactor::of(&config);
    let vault = config["vault"].as_str().unwrap_or_default().to_string();
    let vault = vault.as_str();
    let title = r.whole(&crate::shared::text::one_line::one_line(&title));
    let given = match call.values.value("path") {
        Some(path) => path.to_string(),
        None => {
            let name = name_of(json, &title)?;
            // savedNoteName: an older Mesa's name for it, where only that note exists.
            let legacy = crate::shared::text::slug::truncated(&title, 80);
            let there = |n: &str| scoped(vault, &format!("wiki/notes/{n}.md")) == Ok(true);
            let pick = if legacy != name && !there(&name) && there(&legacy) {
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
    if let Err(why) = scoped(vault, &path) {
        return Err(usage_error(json, &format!("vault path {path} is {why}")));
    }
    let parts: Vec<&str> = path.split('/').collect();
    let bot = crate::bots::note::reports::bot_of(&path);
    if let Some(bot) = bot {
        crate::bots::note::memory::named(call, Some(bot)).map_err(|f| f.answer(json))?;
    }
    let fits = bot.is_some()
        || (parts[0] == "wiki" && parts.len() >= 2)
        || (parts[0] == "projects" && parts.len() >= 3);
    if !fits {
        let message = format!("a note goes under wiki/ or projects/<project>/, not {given}");
        return Err(usage_error(json, &message));
    }
    let in_folder = item_project(&path);
    let flag = call.values.value("project");
    if let (Some(given), Some(folder)) = (flag.filter(|f| !f.is_empty()), &in_folder)
        && given != folder
    {
        let message = format!("{path} is in project {folder}'s folder, not {given}'s");
        return Err(usage_error(json, &message));
    }
    let whom = scope_of(call, flag.or(in_folder.as_deref()))?;
    let (body, argv) = text_in(call, piped.as_deref(), "note", whom.actor.as_ref(), &r)?;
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
            supersedes: None,
        },
        |_| Ok(()),
    )
    .map(|kept| kept.answer(json))
}

/// Faro's odds as the CLI reads them: each option's probability in JavaScript's key order, and the
/// confidence.
type Odds = (Map<String, Value>, Option<f64>);

/// A note's frontmatter and body.
pub(crate) type Note = (Map<String, Value>, String);

/// The CLI's `decimal(value, name)`: `Number(value)`, finite and not blank.
fn decimal(json: bool, value: &str, name: &str) -> Result<f64, ExitCode> {
    let n = crate::shared::formats::js_json::number_of(value);
    if crate::shared::formats::schema::js_trim(value).is_empty() || !n.is_finite() {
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
            probabilities.insert(
                option.to_owned(),
                crate::shared::formats::js_json::number(p),
            );
        }
    }
    let confidence = match call.values.value("confidence") {
        Some(c) => Some(decimal(json, c, "--confidence")?),
        None => None,
    };
    Ok((
        crate::shared::formats::js_json::object_order(probabilities),
        confidence,
    ))
}

/// `unit(value, what)`: a number from 0 to 1, or its usage error.
fn unit(json: bool, value: f64, what: &str) -> Result<f64, ExitCode> {
    if !(0.0..=1.0).contains(&value) {
        let shown = crate::shared::formats::js_json::number_text(value);
        return Err(usage_error(
            json,
            &format!("{what} must be from 0 to 1, not {shown}"),
        ));
    }
    Ok(value)
}

/// `save_scope` with the save's --session, as the answer it gives.
fn scope_of(call: &Call, project: Option<&str>) -> Result<Scope, ExitCode> {
    save_scope(call, project, call.values.value("session")).unwrap_or_else(|| {
        let message = "the save's project or session could not be read";
        Err(crate::cli::output::fail(call.json, "internal", message))
    })
}

/// A number as the note's YAML writes it.
fn yaml_number(p: f64) -> Value {
    crate::shared::formats::yaml::number(p).unwrap_or_else(|| json!(p))
}

/// `saveDecision` up to the keep.
fn decision(
    call: &Call,
    (given, confidence): Odds,
    activate: impl FnOnce(&str) -> Result<(), Failure>,
) -> Result<Kept, ExitCode> {
    let json = call.json;
    let whom = scope_of(call, call.values.value("project"))?;
    let Some(project) = whom.project.clone() else {
        let message = "pass --project, or save it from a session on a project; General has none";
        return Err(usage_error(json, message));
    };
    let mut texts = Vec::new();
    for what in ["title", "decision", "rationale"] {
        texts.push(required(json, call.values.value(what), what)?);
    }
    let config = crate::profile::config::loaded(call)?;
    let r = Redactor::of(&config);
    let vault = config["vault"].as_str().unwrap_or_default().to_string();
    let title = r.whole(&crate::shared::text::one_line::one_line(&texts[0]));
    let (decision, rationale) = (r.whole(&texts[1]), r.whole(&texts[2]));
    let mut probabilities = Map::new();
    for (option, p) in given {
        // odds_of holds numbers only.
        let p = p.as_f64().unwrap_or_default();
        unit(json, p, &format!("the probability of {option}"))?;
        probabilities.insert(r.whole(&option), yaml_number(p));
    }
    let mut odds = Map::new();
    if !probabilities.is_empty() {
        let probabilities = crate::shared::formats::js_json::object_order(probabilities);
        odds.insert("probabilities".into(), Value::Object(probabilities));
    }
    if let Some(c) = confidence {
        unit(json, c, "the confidence")?;
        odds.insert("confidence".into(), yaml_number(c));
    }
    let name = name_of(json, &title)?;
    let day = crate::shared::local_time::today();
    let body = format!(
        "# {title}\n\n{decision}\n\n## Rationale\n\n{rationale}\n\nProject: [[projects/{project}]]\n"
    );
    // Another decision of the same title and day gets `-2`, `-3`, and on: the note that holds
    // this decision is the one it updates.
    let mut path = String::new();
    for n in 1.. {
        path = match n {
            1 => format!("wiki/decisions/{day}-{name}.md"),
            n => format!("wiki/decisions/{day}-{name}-{n}.md"),
        };
        match note_at(json, Path::new(&vault), &path)? {
            None => break,
            Some((fields, there))
                if !(call.name == "impact mark" && fields.contains_key("superseded_by"))
                    && there.starts_with(crate::shared::formats::schema::js_trim(&body)) =>
            {
                break;
            }
            Some(_) => {}
        }
    }
    if let Err(why) = scoped(&vault, &path) {
        return Err(usage_error(json, &format!("vault path {path} is {why}")));
    }
    let mut frontmatter = Map::new();
    frontmatter.insert("type".into(), json!("decision"));
    frontmatter.insert("project".into(), json!(project));
    if let Some(session) = whom.session_id() {
        frontmatter.insert("session".into(), json!(session));
    }
    if call.name == "impact mark" {
        frontmatter.insert(
            crate::vault::reading::decision::LESSON_SOURCE.into(),
            json!(call.arg("moment")),
        );
    }
    frontmatter.extend(odds.clone());
    let mut inputs = Map::new();
    inputs.insert("title".into(), json!(title));
    let argv = if call.name == "impact mark" {
        // Receipts are searchable history. Keep only the source and target of a private lesson.
        vec!["impact".into(), "mark".into(), call.arg("moment").into()]
    } else {
        inputs.insert("decision".into(), json!(decision));
        inputs.insert("rationale".into(), json!(rationale));
        r.argv()
    };
    inputs.extend(odds);
    let supersedes = call.values.value("supersedes");
    let supersedes = supersedes.map(crate::vault::tidy::supersede::note_path);
    if let Some(older) = &supersedes {
        inputs.insert("supersedes".into(), json!(older));
    }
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
            argv,
            supersedes,
        },
        activate,
    )
}

/// `existingNote` for a save: the note at `path`, or the error for one that does not read as a
/// note with frontmatter (a folder, a file that is not UTF-8, frontmatter that is no mapping).
fn note_at(json: bool, vault: &Path, path: &str) -> Result<Option<Note>, ExitCode> {
    existing(vault, path).ok_or_else(|| {
        let message = format!("{}: frontmatter does not parse", vault.join(path).display());
        Failure::new("invalid_config", message).answer(json)
    })
}

/// A note change's one receipt (recordNoteChange) under the vault lock: `{id, path}` and no
/// warning, or null and the recorder's warning when the vault takes no Mesa writes.
pub(crate) fn record_change(
    vault: &Path,
    profile: &str,
    argv: &[String],
    action: crate::receipts::write::Action,
    now: i64,
) -> Option<(Value, Option<String>)> {
    if !crate::receipts::write::accepts_mesa_writes(vault)? {
        let warning = format!(
            "no receipt: {} is not a vault; run mesa vault init",
            vault.display()
        );
        return Some((Value::Null, Some(warning)));
    }
    Some((
        crate::receipts::write::write(vault, profile, argv, action, now)?,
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
    crate::receipts::write::recorded(json, data, &text, recorded)
}

pub(crate) struct Kept {
    pub path: String,
    pub recorded: (Value, Option<String>),
    changed: bool,
}

impl Kept {
    fn answer(self, json: bool) -> ExitCode {
        saved(json, &self.path, self.recorded, self.changed)
    }
}

pub(crate) fn lesson(
    call: &Call,
    project: &str,
    title: &str,
    rationale: &str,
    activate: impl FnOnce(&str) -> Result<(), Failure>,
) -> Result<Kept, ExitCode> {
    writable(call.json)?;
    let mut save = call.clone();
    save.values = save
        .values
        .with("project", project)
        .with("title", title)
        .with("decision", call.flag("lesson"))
        .with("rationale", rationale);
    decision(&save, (Map::new(), None), activate)
}

/// `keep`: log.md required, then under the vault lock the note at its path prepared
/// (prepareKeep): a note there that is the person's refused, its keep blocks kept. One that says
/// the same writes nothing (settleUnchanged); otherwise it is written (applyKeep: a new one gets
/// its index line) with its one receipt (recordNoteChange).
fn keep(
    call: &Call,
    vault: &Path,
    save: Save,
    activate: impl FnOnce(&str) -> Result<(), Failure>,
) -> Result<Kept, ExitCode> {
    let json = call.json;
    crate::vault::daily::require_log(json, vault).ok_or_else(|| {
        let message = format!("{} could not be read", vault.join("log.md").display());
        crate::cli::output::fail(json, "internal", &message)
    })??;
    let profile = crate::profile::context::current(call);
    let unwritten = |what: String| Failure::internal(format!("{what} could not be written"));
    let kept = crate::vault::lock::with_vault_lock(vault, || -> Result<Kept, Failure> {
        let done = |recorded, changed| Kept {
            path: save.path.clone(),
            recorded,
            changed,
        };
        let mut inputs = save.inputs;
        if let Some(id) = call.values.value("review") {
            let review = crate::vault::tidy::review::pending(&vault.to_string_lossy(), id)?;
            if review["reason"] == "contradiction"
                || review["project"] != json!(save.scope.project)
                || review["path"] != json!(save.supersedes)
            {
                return Err(Failure::usage(
                    "Supersede the decision and project shown in this source review",
                ));
            }
            inputs.insert("review".into(), json!(id));
            inputs.insert(
                "evidence".into(),
                crate::vault::tidy::review::evidence(&review),
            );
        }
        let file = vault.join(&save.path);
        let previous = existing(vault, &save.path).ok_or_else(|| {
            Failure::new(
                "invalid_config",
                format!("{}: frontmatter does not parse", file.display()),
            )
        })?;
        if let Some((fields, _)) = &previous {
            refuse_foreign(&file, fields)?;
        }
        let before = previous.as_ref().map_or("", |(_, body)| body.as_str());
        let body = crate::skills::keep_sections::keep_sections(&save.body, before, &save.path)?;
        crate::vault::tidy::citation::preserve(previous.as_ref(), &save.frontmatter, &body)?;
        let (fields, older) = crate::vault::tidy::supersede::linked(
            vault,
            &save.path,
            previous.as_ref().map(|(f, _)| f),
            save.frontmatter,
            save.supersedes.as_deref(),
        )?;
        let now = crate::shared::state::now_ms();
        let link = format!(
            "[[{}]]",
            save.path.strip_suffix(".md").unwrap_or(&save.path)
        );
        inputs.insert("target".into(), json!(save.path));
        let action = crate::receipts::write::Action {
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
        let same = older.is_none()
            && previous
                .as_ref()
                .is_some_and(|(was, b)| *b == body && own_fields(was) == fields);
        let index = || unwritten(vault.join("index.md").display().to_string());
        let receipt = || unwritten(format!("a receipt in {}", vault.join("receipts").display()));
        let finish = |kept| match kept {
            Ok(recorded) => Ok(done(recorded, true)),
            Err(_) if call.name == "impact mark" => Ok(done(
                (
                    Value::Null,
                    Some(
                        "Lesson active, but the vault index or receipt could not be written".into(),
                    ),
                ),
                true,
            )),
            Err(error) => Err(error),
        };
        if same {
            // settleUnchanged: the latest receipt's lost log line back, else the entry now.
            let receipts = crate::receipts::store::list(vault).ok_or_else(|| {
                let shown = vault.join("receipts").display().to_string();
                Failure::internal(format!("a receipt in {shown} does not read"))
            })?;
            if let Some(latest) = receipts
                .into_iter()
                .find(|r| r.outputs.get("target") == Some(&json!(save.path)))
            {
                crate::receipts::write::restore_log_line(vault, &latest.summary, &latest.path, now)
                    .ok_or_else(|| unwritten(vault.join("log.md").display().to_string()))?;
                activate(&save.path)?;
                return Ok(done((Value::Null, None), false));
            }
            activate(&save.path)?;
            return finish(
                record_change(vault, &profile, &save.argv, action, now)
                    .ok_or_else(receipt)
                    .and_then(|recorded| {
                        add_to_index(vault, &link, &save.title).ok_or_else(index)?;
                        Ok(recorded)
                    }),
            );
        }
        let hub = action
            .project
            .as_deref()
            .filter(|_| previous.is_none() && save.kind == "decision")
            .map(ProjectHub::new);
        let apply = |written: &mut dyn FnMut(&str)| {
            if let Some(hub) = &hub
                && hub
                    .create(vault, now)
                    .ok_or_else(|| unwritten(hub.path.clone()))?
            {
                written(&hub.path);
            }
            let before = previous.as_ref().map(|(f, _)| f);
            write_note(vault, &save.path, before, fields, &body, now)
                .ok_or_else(|| unwritten(file.display().to_string()))?;
            written(&save.path);
            if let Some(older) = older {
                older
                    .retire(vault, &save.path, now)
                    .ok_or_else(|| unwritten("the decision it supersedes".into()))?;
                if let Some(path) = save.supersedes.as_deref() {
                    written(path);
                }
            }
            activate(&save.path)?;
            let kept = (|| {
                if previous.is_none() {
                    add_to_index(vault, &link, &save.title).ok_or_else(index)?;
                    written("index.md");
                }
                record_change(vault, &profile, &save.argv, action, now).ok_or_else(receipt)
            })();
            finish(kept)
        };
        if call.values.given("review") || call.name == "impact mark" {
            let mut paths = vec![save.path.as_str()];
            paths.extend(save.supersedes.as_deref());
            paths.extend(hub.as_ref().map(|h| h.path.as_str()));
            if previous.is_none() {
                paths.push("index.md");
            }
            crate::vault::tidy::review::with_receipt(vault, &paths, apply)
        } else {
            apply(&mut |_| {})
        }
    });
    kept.and_then(|k| k).map_err(|failure| failure.answer(json))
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
    write_note_text(vault, path, previous, fields, body, now).map(drop)
}

/// Return exactly the bytes written, even if an external editor replaces the file.
pub(crate) fn write_note_text(
    vault: &Path,
    path: &str,
    previous: Option<&Map<String, Value>>,
    fields: Map<String, Value>,
    body: &str,
    now: i64,
) -> Option<String> {
    let file = vault.join(path);
    let text = note_text(previous, &fields, body, now)?;
    fs::create_dir_all(file.parent()?).ok()?;
    crate::shared::state::write_atomic(&file, text.as_bytes(), 0o666)?;
    Some(text)
}

/// The page a decision links to before the project has a brief or imports.
pub(crate) struct ProjectHub {
    pub path: String,
    pub fields: Map<String, Value>,
    pub body: String,
}

impl ProjectHub {
    pub fn new(project: &str) -> Self {
        Self {
            path: format!("projects/{project}.md"),
            fields: Map::from_iter([
                ("type".into(), json!("project")),
                ("project".into(), json!(project)),
            ]),
            body: format!("# {project}\n"),
        }
    }

    /// Return true only if we created the page, so rollback never takes an editor's file.
    pub fn create(&self, vault: &Path, now: i64) -> Option<bool> {
        if self.path.matches('/').count() != 1 {
            return None;
        }
        if scope(vault.to_str()?, &self.path)?.ok()? {
            return Some(false);
        }
        let text = note_text(None, &self.fields, &self.body, now)?;
        fs::create_dir_all(vault.join("projects")).ok()?;
        crate::shared::state::create_atomic(&vault.join(&self.path), text.as_bytes(), 0o666)
    }
}

fn note_text(
    previous: Option<&Map<String, Value>>,
    fields: &Map<String, Value>,
    body: &str,
    now: i64,
) -> Option<String> {
    let time = crate::receipts::write::note_time(now)?;
    let created = previous
        .and_then(|f| f.get("created").filter(|c| !c.is_null()).cloned())
        .unwrap_or_else(|| json!(time));
    let mut frontmatter = Map::new();
    frontmatter.insert("created".into(), created);
    frontmatter.insert("updated".into(), json!(time));
    frontmatter.insert("source".into(), json!("mesa"));
    frontmatter.extend(own_fields(fields));
    let yaml = crate::shared::formats::yaml::write(&Value::Object(frontmatter), None);
    Some(format!("---\n{yaml}---\n{body}"))
}

/// `existingNote`: the note at `path`, its frontmatter (an object) and body; `Some(None)` when
/// nothing is there, `None` for one the original reads (a link, CRs, YAML shared/formats/yaml.rs leaves).
pub(crate) fn existing(vault: &Path, path: &str) -> Option<Option<(Map<String, Value>, String)>> {
    let file = vault.join(path);
    match fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(None),
        Ok(meta) if meta.is_file() => {}
        _ => return None,
    }
    let text = fs::read_to_string(&file).ok()?;
    let (fields, body) = crate::vault::reading::note::note(&text)?;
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
    if crate::profile::context::agent().is_some()
        && crate::vault::reading::decision::private_lesson(
            file,
            fields.get(crate::vault::reading::decision::LESSON_SOURCE),
        )
    {
        return Err(Failure::usage("Only a person can change an Impact lesson"));
    }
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
