//! The refusals core gives when what a command names is not there: a session, a project, a
//! folder, a profile to restore into, or a project a vault save is for. Anything past them goes
//! to the original.

use std::path::Path;
use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        // A session id has no colon; a source with one (docker:, file:) is read elsewhere.
        // The CLI reads --tail and --count as whole numbers before anything else.
        "logs" => {
            if let Some(code) = whole_flag(call, "tail") {
                return Some(code);
            }
            if call.one("source")?.contains(':') {
                return None;
            }
            session(call, call.one("source")?)
        }
        "chat" => {
            if call.values.value("count") != Some("all")
                && let Some(code) = whole_flag(call, "count")
            {
                return Some(code);
            }
            // sessionChat checks the count before it reads the record, a follow's too.
            if call.values.value("count").and_then(whole) == Some(0) {
                return Some(usage_error(json, "count must be a whole number above 0"));
            }
            let session = session(call, call.one("session")?);
            if call.values.given("action") {
                return session.or_else(|| Some(crate::sessions::input::chat::answer(call)));
            }
            if call.values.given("follow") {
                return session.or_else(|| crate::sessions::host::chat_follow::answer(call));
            }
            session.or_else(|| crate::sessions::native::chat::answer(call))
        }
        "review preview" | "review send" | "review change-preview" | "review change-send" => {
            let what = if call.name.contains("change") {
                "change"
            } else {
                "response"
            };
            if call.values.value("selection-profile")? != crate::profile::context::name(call)? {
                let message = format!("the {what} belongs to another Mesa profile");
                return Some(usage_error(json, &message));
            }
            let found = session(call, call.one("session")?);
            if call.name == "review preview" || call.name == "review send" {
                return found.or_else(|| crate::sessions::native::responses::preview(call));
            }
            found.or_else(|| crate::sessions::input::change_review::preview(call))
        }
        "reports reply" => crate::reports::reply::answer(call),
        // momentOf: the Decision log's lines, then the vault's receipts.
        "impact mark" if !call.arg("moment").starts_with("failure-") => {
            if crate::profile::fresh::has_files(Path::new(&crate::profile::context::path(
                call,
                "decisionLog",
            )?)) {
                return None;
            }
            let config = match crate::profile::config::open(call)? {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            // findReceipt: a receipt file named for the id may be a Moment, which the original marks.
            let moment = call.one("moment")?;
            let named = format!("-{moment}.md");
            let vault = Path::new(config["vault"].as_str()?);
            if crate::receipts::store::files(vault)?
                .iter()
                .any(|p| p.ends_with(&named))
            {
                return None;
            }
            let message = format!("no Moment with id {moment}; see mesa impact --json");
            Some(fail(json, "not_found", &message))
        }
        "commands" => crate::agents::commands::answer(call),
        "view" => crate::sessions::window::view::answer(call),
        "discover adopt" => crate::sessions::start::discover_adopt::answer(call),
        "backup restore" => crate::profile::backup::restore(call),
        _ => None,
    }
}

/// `store.get(id)` on an id with no record: core's `not_found`, or `None` when a file is there.
pub fn session(call: &Call, id: &str) -> Option<ExitCode> {
    Some(session_failure(call, id)?.answer(call.json))
}

/// `session`'s refusal, for the caller to say.
pub fn session_failure(call: &Call, id: &str) -> Option<crate::cli::output::Failure> {
    let message = if crate::profile::context::is_foreign_id(id) {
        format!("{id}: session not managed by mesa")
    } else if !crate::profile::context::has_record(call, id)? {
        format!("no session {id}")
    } else {
        let dir = crate::profile::context::path(call, "sessions")?;
        return crate::sessions::record::store::rules_refusal(Path::new(&dir), id);
    };
    Some(crate::cli::output::Failure::new("not_found", message))
}

/// Whether the profile's sessions folder holds any record file.
pub fn has_records(call: &Call) -> Option<bool> {
    let dir = crate::profile::context::path(call, "sessions")?;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Some(false);
    };
    Some(
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".json")),
    )
}

/// `wholeNumber` in the CLI: trimmed, only digits, and a safe integer.
pub(crate) fn whole(value: &str) -> Option<u64> {
    let trimmed = crate::shared::formats::schema::js_trim(value);
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<u64>().ok().filter(|n| *n < (1 << 53))
}

/// The CLI's usage error for a `--<flag>` that is no whole number; none when it is, or not given.
pub(crate) fn whole_flag(call: &Call, flag: &str) -> Option<ExitCode> {
    let value = call.values.value(flag)?;
    whole(value).is_none().then(|| {
        usage_error(
            call.json,
            &format!("--{flag} must be a whole number, not {value}"),
        )
    })
}
