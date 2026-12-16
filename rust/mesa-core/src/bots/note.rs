//! A bot's vault note, `bots/<name>.md`: its purpose and its memory under their headings. Mesa
//! changes only the section it was asked to, so what a person adds to the note stays.

use std::ops::Range;
use std::path::Path;

use serde_json::{Value, json};

use crate::bots::reports;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::receipts::write::Action;
use crate::shared::schema::js_trim;
use crate::vault::save::{Note, Redactor};

const PURPOSE: &str = "Purpose";
const MEMORY: &str = "Memory";
/// In bytes, as the brief that holds it has to fit tmux's command (bots/brief.rs).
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
    Err(Failure::new("usage", message))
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

/// Where the text under `## <heading>` runs: to the next heading of its level or above.
fn section(body: &str, heading: &str) -> Option<Range<usize>> {
    let mut at = 0;
    let mut start = None;
    for line in body.split_inclusive('\n') {
        let text = line.trim_end();
        match start {
            None if text
                .strip_prefix("## ")
                .is_some_and(|h| h.trim() == heading) =>
            {
                start = Some(at + line.len());
            }
            Some(from) if is_heading(text) => return Some(from..at),
            _ => {}
        }
        at += line.len();
    }
    start.map(|from| from..at)
}

fn is_heading(line: &str) -> bool {
    line.starts_with("# ") || line.starts_with("## ")
}

/// The text under `## <heading>`, trimmed; empty when the note has none.
fn text_of<'a>(body: &'a str, heading: &str) -> &'a str {
    section(body, heading).map_or("", |range| js_trim(&body[range]))
}

/// `text` put under `## <heading>`, which is added at the end of a note without it.
fn set_section(body: &mut String, heading: &str, text: &str) {
    let range = section(body, heading).unwrap_or_else(|| {
        if !body.is_empty() && !body.ends_with("\n\n") {
            body.push_str(if body.ends_with('\n') { "\n" } else { "\n\n" });
        }
        body.push_str(&format!("## {heading}\n"));
        body.len()..body.len()
    });
    let text = if text.is_empty() {
        String::new()
    } else {
        format!("\n{text}\n")
    };
    let gap = if range.end == body.len() { "" } else { "\n" };
    body.replace_range(range, &format!("{text}{gap}"));
}

pub(crate) fn purpose(body: &str) -> &str {
    text_of(body, PURPOSE)
}

pub(crate) fn set_purpose(body: &mut String, text: &str) {
    set_section(body, PURPOSE, text);
}

/// The memory's lines, oldest first: each bullet under its heading.
pub(crate) fn memory(body: &str) -> Vec<&str> {
    text_of(body, MEMORY)
        .lines()
        .filter_map(|line| line.strip_prefix("- "))
        .collect()
}

/// `line` added as the memory's last.
pub(crate) fn add_memory(body: &mut String, line: &str) {
    let kept = text_of(body, MEMORY);
    let text = if kept.is_empty() {
        format!("- {line}")
    } else {
        format!("{kept}\n- {line}")
    };
    set_section(body, MEMORY, &text);
}

/// The memory's line `number`, from 1 as `memory` lists them, taken out with the indented lines a
/// person wrote under it; none when there is no such line.
pub(crate) fn remove_memory(body: &mut String, number: usize) -> Option<String> {
    let gone = memory(body).get(number.checked_sub(1)?)?.to_string();
    let mut at = 0;
    let mut inside = false;
    let kept: Vec<&str> = text_of(body, MEMORY)
        .lines()
        .filter(|line| {
            if line.starts_with("- ") {
                at += 1;
            }
            inside = (line.starts_with("- ") && at == number)
                || (inside && line.starts_with([' ', '\t']));
            !inside
        })
        .collect();
    let text = kept.join("\n");
    set_section(body, MEMORY, js_trim(&text));
    Some(gone)
}

/// A purpose as the note keeps it: trimmed and redacted, or why it cannot be one.
pub(crate) fn checked_purpose(config: &Value, text: &str) -> Result<String, Failure> {
    let text = Redactor::of(config).whole(js_trim(text));
    let bytes = text.len();
    if bytes > PURPOSE_BYTES {
        let message = format!("a purpose is at most {PURPOSE_BYTES} bytes, not {bytes}");
        return Err(Failure::new("usage", message));
    }
    if text.lines().any(is_heading) {
        let message = "a purpose has no # or ## headings of its own: its note's headings end it";
        return Err(Failure::new("usage", message));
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
    let vault = vault(config);
    crate::vault::daily::log_failure(vault)?;
    let now_name = of.renamed.unwrap_or(of.bot);
    let (from, to) = (path(of.bot), path(now_name));
    crate::shared::locked::with_vault_lock(vault, || {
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
            return Err(Failure::new("usage", message));
        }
        let before = previous.as_ref().map(|(_, body)| body.clone());
        let mut body = before
            .clone()
            .unwrap_or_else(|| format!("# {now_name}\n\n## {PURPOSE}\n\n## {MEMORY}\n"));
        let out = edit(&mut body)?;
        if before.as_ref() == Some(&body) && of.renamed.is_none() {
            return Ok((out, (Value::Null, None)));
        }
        if of.renamed.is_some() {
            retitle(&mut body, of.bot, now_name);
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
        .map(|word| crate::shared::redact::text(word, &secrets))
        .collect();
    crate::vault::save::record_change(vault, &profile, &argv, action, now)
        .ok_or_else(|| unwritten(vault, "receipts"))
}

fn link(name: &str) -> String {
    format!("[[bots/{name}]]")
}

/// The note's title line, when it is still the bot's old name, in its new one.
fn retitle(body: &mut String, old: &str, new: &str) {
    let title = format!("# {old}");
    let line = body.lines().next().unwrap_or_default();
    if line.trim_end() == title {
        body.replace_range(..line.len(), &format!("# {new}"));
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_one_section_and_keeps_the_rest() {
        let mut body = "# scout\n\n## Purpose\n\n## Memory\n".to_owned();
        assert_eq!(purpose(&body), "");
        set_purpose(&mut body, "Watch the tides.\n\nBe brief.");
        assert_eq!(
            body,
            "# scout\n\n## Purpose\n\nWatch the tides.\n\nBe brief.\n\n## Memory\n"
        );
        assert_eq!(purpose(&body), "Watch the tides.\n\nBe brief.");
        body.push_str("\n- 2026-01-01: metres\n\n## Mine\n\nkept\n");
        set_purpose(&mut body, "");
        assert_eq!(
            body,
            "# scout\n\n## Purpose\n\n## Memory\n\n- 2026-01-01: metres\n\n## Mine\n\nkept\n"
        );
    }

    #[test]
    fn adds_and_removes_one_memory_line() {
        let mut body = "# scout\n\n## Purpose\n\n## Memory\n".to_owned();
        for line in ["a: one", "b: two", "c: three"] {
            add_memory(&mut body, line);
        }
        assert!(
            body.ends_with("## Memory\n\n- a: one\n- b: two\n- c: three\n"),
            "{body}"
        );
        body = body.replace("- b: two\n", "- b: two\n  more on two\n") + "\n## Mine\n";
        assert_eq!(remove_memory(&mut body, 2).as_deref(), Some("b: two"));
        assert_eq!(memory(&body), ["a: one", "c: three"]);
        assert!(body.ends_with("- c: three\n\n## Mine\n") && !body.contains("more on two"));
        assert_eq!(remove_memory(&mut body, 3), None);
        assert_eq!(remove_memory(&mut body, 0), None);
    }

    #[test]
    fn adds_the_section_a_person_removed() {
        let mut body = "my notes".to_owned();
        set_purpose(&mut body, "Watch.");
        assert_eq!(body, "my notes\n\n## Purpose\n\nWatch.\n");
    }
}
