//! A bot's vault note, `bots/<name>.md`, read, written and moved with its receipt. What it says is
//! text.rs's.

pub mod dashboard;
pub mod memory;
pub mod reports;
pub mod text;

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::receipts::write::Action;
use crate::shared::formats::schema::js_trim;
use crate::vault::save::{Note, Redactor};

/// In bytes, as the brief that holds it has to fit tmux's command (bots/home/brief.rs).
const PURPOSE_BYTES: usize = 4000;

/// A receipt and the warning when none was kept.
pub(crate) type Recorded = (Value, Option<String>);

/// The note's path in the vault.
pub(crate) fn path(name: &str) -> String {
    format!("bots/{name}.md")
}

/// The vault of the profile's `config`.
pub(crate) fn vault(config: &Value) -> &Path {
    Path::new(config["vault"].as_str().unwrap_or_default())
}

pub(crate) fn exists(config: &Value, name: &str) -> bool {
    std::fs::symlink_metadata(vault(config).join(path(name))).is_ok()
}

/// A rename to `name` would write over a note the vault has: one a removed bot left, or a person's.
pub(crate) fn refuse_taken(config: &Value, name: &str) -> Result<(), Failure> {
    if !exists(config, name) {
        return Ok(());
    }
    let note = path(name);
    let message = format!("the vault has a note {note} already: move it or pick another name");
    Err(Failure::usage(message))
}

/// The text of bot `name`'s note past its frontmatter; empty when there is none.
pub(crate) fn body(config: &Value, name: &str) -> Result<String, Failure> {
    let found = there(vault(config), &path(name))?;
    Ok(found.map(|(_, body)| body).unwrap_or_default())
}

pub(crate) fn there(vault: &Path, path: &str) -> Result<Option<Note>, Failure> {
    crate::vault::save::existing(vault, path).ok_or_else(|| {
        let file = vault.join(path);
        let message = format!("{}: frontmatter does not parse", file.display());
        Failure::new("invalid_config", message)
    })
}

/// A purpose as the note keeps it: trimmed and redacted, or why it cannot be one.
pub(crate) fn checked_purpose(config: &Value, text: &str) -> Result<String, Failure> {
    let text = Redactor::of(config).whole(js_trim(text));
    let bytes = text.len();
    if bytes > PURPOSE_BYTES {
        let message = format!("a purpose is at most {PURPOSE_BYTES} bytes, not {bytes}");
        return Err(Failure::usage(message));
    }
    if text.lines().any(text::is_heading) {
        let message = "a purpose has no # or ## headings of its own: its note's headings end it";
        return Err(Failure::usage(message));
    }
    Ok(text)
}

/// One change of a bot's note.
pub(crate) struct Change<'a> {
    pub bot: &'a str,
    /// Its name after a rename, which moves the note and its index line.
    pub renamed: Option<&'a str>,
    /// What its receipt says was done.
    pub said: &'a str,
}

/// `edit` made to the bot's note (a new one when there is none) under the vault's lock, with one
/// receipt; a note it leaves as it was is not written.
pub(crate) fn change<T>(
    call: &Call,
    config: &Value,
    of: &Change,
    edit: impl FnOnce(&mut String) -> Result<T, Failure>,
) -> Result<(T, Recorded), Failure> {
    change_then(call, config, of, edit, Ok)
}

/// `change`, with `then` run on what `edit` gave once the note has it, under the same lock: for what
/// must not be kept of a change that was not written.
pub(crate) fn change_then<T, U>(
    call: &Call,
    config: &Value,
    of: &Change,
    edit: impl FnOnce(&mut String) -> Result<T, Failure>,
    then: impl FnOnce(T) -> Result<U, Failure>,
) -> Result<(U, Recorded), Failure> {
    let vault = vault(config);
    crate::vault::daily::log_failure(vault)?;
    let now_name = of.renamed.unwrap_or(of.bot);
    let (from, to) = (path(of.bot), path(now_name));
    crate::vault::lock::with_vault_lock(vault, || {
        let previous = there(vault, &from)?;
        if let Some((fields, _)) = &previous {
            crate::vault::save::refuse_foreign(&vault.join(&from), fields)?;
        }
        if of.renamed.is_some() {
            refuse_taken(config, now_name)?;
        }
        let folders = [of.bot, now_name].map(|name| vault.join(reports::folder(name)));
        let moves = of.renamed.is_some() && folders[0].is_dir();
        if moves && folders[1].exists() {
            let shown = reports::folder(now_name);
            let message = format!("the vault has reports in {shown} already: move them first");
            return Err(Failure::usage(message));
        }
        let before = previous.as_ref().map(|(_, body)| body.clone());
        let mut body = before.clone().unwrap_or_else(|| text::blank(now_name));
        let out = edit(&mut body)?;
        if before.as_ref() == Some(&body) && of.renamed.is_none() {
            return Ok((then(out)?, (Value::Null, None)));
        }
        if of.renamed.is_some() {
            text::retitle(&mut body, of.bot, now_name);
        }
        let mut fields = previous
            .as_ref()
            .map(|(fields, _)| fields.clone())
            .unwrap_or_default();
        fields.insert("type".into(), json!("bot"));
        fields.insert("bot".into(), json!(now_name));
        let unwritten = |what: &str| unwritten(vault, what);
        // First, so that a move that fails leaves the bot as it was.
        if moves {
            std::fs::rename(&folders[0], &folders[1])
                .map_err(|_| unwritten(&reports::folder(now_name)))?;
        }
        let now = crate::shared::state::now_ms();
        let was = previous.as_ref().map(|(fields, _)| fields);
        crate::vault::save::write_note(vault, &to, was, fields, &body, now)
            .ok_or_else(|| unwritten(&to))?;
        let out = then(out)?;
        let link = link(now_name);
        if of.renamed.is_some() {
            // A note that was never there has no file to take away.
            let _ = std::fs::remove_file(vault.join(&from));
            relink(vault, of.bot, now_name).ok_or_else(|| unwritten("index.md"))?;
        }
        crate::vault::save::add_to_index(vault, &link, &format!("bot {now_name}"))
            .ok_or_else(|| unwritten("index.md"))?;
        let recorded = receipt(call, config, now_name, &to, of.said, now)?;
        Ok((out, recorded))
    })?
}

/// A note of the vault that could not be written.
pub(crate) fn unwritten(vault: &Path, what: &str) -> Failure {
    let shown = vault.join(what).display().to_string();
    Failure::internal(format!("{shown} could not be written"))
}

/// The receipt of a change to the note `target` of `bot`, `said` in its summary.
pub(crate) fn receipt(
    call: &Call,
    config: &Value,
    bot: &str,
    target: &str,
    said: &str,
    now: i64,
) -> Result<Recorded, Failure> {
    let vault = vault(config);
    let link = format!("[[{}]]", target.trim_end_matches(".md"));
    let caller = crate::receipts::record_scope::caller(call).flatten();
    let session = caller
        .as_ref()
        .and_then(|r| r["id"].as_str())
        .map(str::to_owned);
    let action = Action {
        kind_type: "action",
        kind: "vault-change",
        summary: format!("{said} in {link}"),
        actor: session.clone(),
        session,
        inputs: json!({"bot": bot, "target": target}),
        outputs: json!({"target": target, "link": link}),
        ..Default::default()
    };
    let profile = crate::profile::context::current(call);
    let secrets = crate::profile::config::secrets(config);
    let argv: Vec<String> = crate::cli::dispatch::args()
        .iter()
        .map(|word| crate::shared::text::redact::text(word, &secrets))
        .collect();
    crate::vault::save::record_change(vault, &profile, &argv, action, now)
        .ok_or_else(|| unwritten(vault, "receipts"))
}

fn link(name: &str) -> String {
    format!("[[bots/{name}]]")
}

/// The note of `name` as it `was`, gone with its index line when there was none: of a bot that was
/// never whole (bots/team/undo.rs).
pub(crate) fn put_back(config: &Value, name: &str, was: Option<&str>) -> Result<(), Failure> {
    let vault = vault(config);
    crate::vault::lock::with_vault_lock(vault, || {
        let file = vault.join(path(name));
        if let Some(was) = was {
            return crate::shared::state::write_atomic(&file, was.as_bytes(), 0o666)
                .ok_or_else(|| unwritten(vault, &path(name)));
        }
        let _ = std::fs::remove_file(file);
        let index = vault.join("index.md");
        let Ok(text) = std::fs::read_to_string(&index) else {
            return Ok(());
        };
        let next = text.replace(&format!("- {}: bot {name}\n", link(name)), "");
        match next == text {
            true => Ok(()),
            false => crate::shared::state::write_atomic(&index, next.as_bytes(), 0o666)
                .ok_or_else(|| unwritten(vault, "index.md")),
        }
    })?
}

/// index.md's line of the note, under its new name.
fn relink(vault: &Path, old: &str, new: &str) -> Option<()> {
    let index = vault.join("index.md");
    let Ok(text) = std::fs::read_to_string(&index) else {
        return Some(());
    };
    let line = |name: &str| format!("- {}: bot {name}\n", link(name));
    let next = text
        .replace(&line(old), &line(new))
        .replace(&link(old), &link(new))
        .replace(
            &format!("[[{}/", reports::folder(old)),
            &format!("[[{}/", reports::folder(new)),
        );
    if next == text {
        return Some(());
    }
    crate::shared::state::write_atomic(&index, next.as_bytes(), 0o666)
}
