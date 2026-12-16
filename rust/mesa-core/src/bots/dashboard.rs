//! A bot's dashboard: the vault note `bots/<name>/dashboard.md` the bot writes through
//! `mesa vault save note`, and the version of it the person kept, `dashboard-kept.md` beside it. What
//! the bot writes is a draft until the person keeps it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::bots::note::{self, Recorded};
use crate::bots::{reports, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::vault::save::Note;

/// The file the bot writes, in its folder of the vault.
pub(crate) const FILE: &str = "dashboard.md";
const KEPT: &str = "dashboard-kept.md";

pub(crate) fn path(name: &str, file: &str) -> String {
    format!("{}/{file}", reports::folder(name))
}

/// A version as the app shows it: its text and when it was written or kept.
fn version(note: &Note) -> Value {
    json!({"text": note.1, "at": note.0.get("updated")})
}

/// The bot's version and the kept one; the first is none when it says what the second does.
struct Versions {
    written: Option<Note>,
    kept: Option<Note>,
}

impl Versions {
    fn read(vault: &Path, name: &str) -> Result<Versions, Failure> {
        Ok(Versions {
            written: note::there(vault, &path(name, FILE))?,
            kept: note::there(vault, &path(name, KEPT))?,
        })
    }

    fn draft(&self) -> Option<&Note> {
        let kept = self.kept.as_ref().map(|(_, body)| body);
        self.written.as_ref().filter(|(_, body)| Some(body) != kept)
    }

    fn shown(&self, name: &str) -> Value {
        json!({
            "bot": name,
            "path": path(name, FILE),
            "draft": self.draft().map(version),
            "kept": self.kept.as_ref().map(version),
        })
    }
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let change = match call.name.as_str() {
        "bots dashboard keep" => Some(true),
        "bots dashboard discard" => Some(false),
        _ => None,
    };
    let config = crate::profile::config::opened(call)?;
    let bot = store::get(call, call.arg("name"))?;
    let name = bot["name"].as_str().unwrap_or_default();
    let vault = note::vault(&config);
    let Some(keep) = change else {
        let versions = Versions::read(vault, name)?;
        let text = match (versions.draft(), &versions.kept) {
            (Some((_, body)), _) => format!("draft, not kept yet:\n{}", body.trim_end()),
            (None, Some((_, body))) => body.trim_end().to_owned(),
            (None, None) => format!("{name} has no dashboard yet"),
        };
        return Ok(say_data(call.json, &versions.shown(name), &text));
    };
    let recorded =
        crate::shared::locked::with_vault_lock(vault, || settle(call, &config, name, keep))??;
    let text = match keep {
        true => format!("kept the draft of {name}'s dashboard"),
        false => format!("discarded the draft of {name}'s dashboard"),
    };
    let shown = Versions::read(vault, name)?.shown(name);
    Ok(crate::receipts::write::recorded(
        call.json, shown, &text, recorded,
    ))
}

/// The draft kept, or put back to the kept version, for a caller that holds the vault's lock.
fn settle(call: &Call, config: &Value, name: &str, keep: bool) -> Result<Recorded, Failure> {
    let vault = note::vault(config);
    let versions = Versions::read(vault, name)?;
    let Some((fields, body)) = versions.draft() else {
        let message = format!("{name}'s dashboard has no draft; see mesa bots dashboard {name}");
        return Err(Failure::new("not_found", message));
    };
    crate::vault::save::refuse_foreign(&vault.join(path(name, FILE)), fields)?;
    let now = crate::shared::state::now_ms();
    let write =
        |file: &str, was: Option<&Map<String, Value>>, fields: &Map<String, Value>, body: &str| {
            crate::vault::save::write_note(vault, &path(name, file), was, fields.clone(), body, now)
                .ok_or_else(|| note::unwritten(vault, &path(name, file)))
        };
    let was = versions.kept.as_ref();
    match (keep, was) {
        (true, _) => write(KEPT, was.map(|(fields, _)| fields), fields, body)?,
        (false, Some((kept, body))) => write(FILE, Some(fields), kept, body)?,
        (false, None) => std::fs::remove_file(vault.join(path(name, FILE)))
            .map_err(|_| note::unwritten(vault, &path(name, FILE)))?,
    }
    let said = match keep {
        true => format!("Kept the draft of bot {name}'s dashboard"),
        false => format!("Discarded the draft of bot {name}'s dashboard"),
    };
    note::receipt(call, config, name, &path(name, FILE), &said, now)
}
