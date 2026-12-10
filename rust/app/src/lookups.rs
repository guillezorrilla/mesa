//! The refusals core gives when what a command names is not there: a session, a project, a
//! folder, a profile to restore into, or a project a vault save is for. Anything past them goes
//! to the original.

use std::path::Path;
use std::process::ExitCode;

use crate::dispatch::Call;
use crate::output::{fail, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        // store.update under the record's lock, which reads it first.
        "browser clear" => session(call, call.one("session")?),
        // A session id has no colon; a source with one (docker:, file:) is read elsewhere.
        "logs" if !call.one("source")?.contains(':') => {
            if !call.values.value("tail").is_none_or(digits) {
                return None;
            }
            session(call, call.one("source")?)
        }
        "chat" if !call.values.given("follow") => {
            let count = call.values.value("count");
            if !count.is_none_or(|c| digits(c) && !c.trim_start_matches('0').is_empty()) {
                return None;
            }
            session(call, call.one("session")?)
        }
        "review preview" | "review send" | "review change-preview" | "review change-send" => {
            let what = if call.name.contains("change") {
                "change"
            } else {
                "response"
            };
            if call.values.value("selection-profile")? != crate::profile::name(call)? {
                let message = format!("the {what} belongs to another Mesa profile");
                return Some(usage_error(json, &message));
            }
            session(call, call.one("session")?)
        }
        // The report ledger: with no file, no question.
        "reports reply" => {
            if Path::new(&crate::profile::path(call, "reports")?).exists() {
                return None;
            }
            let message = format!("no question {}; see mesa reports", call.one("question")?);
            Some(fail(json, "not_found", &message))
        }
        // momentOf: the Decision log's lines, then the vault's receipts.
        "impact mark" => {
            if crate::fresh::has_files(Path::new(&crate::profile::path(call, "decisionLog")?)) {
                return None;
            }
            let config = match crate::config::open(call)? {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let receipts = Path::new(config["vault"].as_str()?).join("receipts");
            if crate::fresh::has_files(&receipts) {
                return None;
            }
            let moment = call.one("moment")?;
            let message = format!("no Moment with id {moment}; see mesa impact --json");
            Some(fail(json, "not_found", &message))
        }
        "commands" => {
            if let Some(agent) = call.values.value("agent")
                && !["claude", "codex", "antigravity"].contains(&agent)
            {
                let message = format!("unknown agent {agent}; use claude, codex or antigravity");
                return Some(usage_error(json, &message));
            }
            // store.list() reads every record, and one that does not read fails the call.
            if has_records(call)? {
                return None;
            }
            crate::projects::opened(call, call.one("target")?)?.err()
        }
        // Every inventory id is a file's absolute path: a relative one names nothing there.
        "instructions read" | "instructions write" | "skills read" | "skills write"
            if !call.values.given("project") && !call.values.given("file") =>
        {
            let id = call.one("id")?;
            if id.starts_with('/') {
                return None;
            }
            let message = if call.name.starts_with("skills") {
                // The skills service opens the profile before its inventory.
                if let Err(code) = crate::config::open(call)? {
                    return Some(code);
                }
                format!("skill {id} is unavailable")
            } else {
                format!("instruction file {id} is unavailable")
            };
            Some(fail(json, "not_found", &message))
        }
        // startRun, after runDeps opened the profile: no project to run on.
        "run" => {
            let given = |f: &str| call.values.given(f);
            if given("project") || given("session") || given("timeout") {
                return None;
            }
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let message =
                "pass --project <name>, or --session <id> to run it on that session's project";
            Some(usage_error(json, message))
        }
        // typeLine: a line that types something, then terminalWindow: a person, then the record.
        "type" if crate::profile::window_id().is_none() => {
            let line = call.one("line")?;
            let printable = line.bytes().all(|b| (0x20..0x7f).contains(&b));
            if !printable || line.trim().is_empty() {
                return None;
            }
            session(call, call.one("session")?)
        }
        // imports.item opens the profile and finds the project first.
        "import goal" if !call.values.given("as") => {
            if call.values.given("prompt") && call.values.given("no-prompt") {
                return Some(usage_error(json, "pass --prompt or --no-prompt, not both"));
            }
            crate::projects::opened(call, call.values.value("project")?)?.err()
        }
        // The rule is parsed before the profile opens: a plain word is a string, not a rule.
        "automations add" => {
            let definition = call.one("definition")?;
            if !plain_word(definition) {
                return None;
            }
            let message = "Invalid input: expected object, received string";
            let details = serde_json::json!({"issues": [{"path": "", "message": message}]});
            Some(crate::output::fail_with(
                json,
                "invalid_config",
                &format!("automation: (root): {message}"),
                Some(details),
            ))
        }
        "vault read" => {
            let config = match crate::config::open(call)? {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let vault = config["vault"].as_str()?;
            let path = call.one("path")?;
            // One plain name in the vault's own folder, nothing there: listVault cannot list it.
            const INTERNALS: [&str; 5] = [".obsidian", ".mesa", ".trash", ".git", ".ds_store"];
            let plain = !path.is_empty()
                && path != "."
                && path != ".."
                && !path.contains('/')
                && !INTERNALS.contains(&path.to_lowercase().as_str());
            if !plain || !Path::new(vault).is_dir() {
                return None;
            }
            if std::fs::symlink_metadata(Path::new(vault).join(path)).is_ok() {
                return None;
            }
            Some(fail(
                json,
                "not_found",
                &format!("no item at {path} in {vault}"),
            ))
        }
        "vault search" if !call.values.given("limit") => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let words = call.rest("words");
            if !words.iter().all(|w| crate::schema::js_trim(w).is_empty()) {
                return None;
            }
            Some(usage_error(json, "search the vault for at least one word"))
        }
        "projects visit" => crate::projects::opened(call, call.one("name")?)?.err(),
        "register" => {
            // validatedLabel comes first.
            if call.values.value("label").is_some() {
                return None;
            }
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let dir = crate::opened::absolute(call.one("path")?)?;
            if Path::new(&dir).exists() {
                return None;
            }
            Some(fail(json, "not_found", &format!("{dir} does not exist")))
        }
        "discover adopt" => {
            let more = !call.rest("more").is_empty();
            if more || call.values.given("ids") || call.values.given("days") {
                return None;
            }
            // adoptDeps opens the profile before the folder is checked.
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            crate::opened::not_a_folder(call, call.one("path")?)
        }
        "backup restore" => {
            let name = crate::profile::name(call)?;
            let root = crate::profile::path(call, "root")?;
            if !Path::new(&root).exists() {
                return None;
            }
            let message = format!("profile {name} already exists; choose a new profile");
            Some(usage_error(json, &message))
        }
        "vault save decision" => {
            // The flags are read before the save: --probability, then --confidence.
            let plain = call.values.values("probability").iter().all(|word| {
                word.rfind('=')
                    .is_some_and(|at| at > 0 && plain_number(&word[at + 1..]))
            });
            let options: Vec<&str> = call
                .values
                .values("probability")
                .iter()
                .filter_map(|w| w.rfind('=').map(|at| &w[..at]))
                .collect();
            let twice = (1..options.len()).any(|i| options[..i].contains(&options[i]));
            if !plain || twice || !call.values.value("confidence").is_none_or(plain_number) {
                return None;
            }
            let read_only = std::env::var_os("MESA_VAULT_READ_ONLY").is_some_and(|v| !v.is_empty());
            let given = call.values.given("project") || call.values.given("session");
            if read_only || given || crate::profile::window_id().is_some() {
                return None;
            }
            Some(usage_error(
                json,
                "pass --project, or save it from a session on a project; General has none",
            ))
        }
        _ => None,
    }
}

/// `store.get(id)` on an id with no record: core's `not_found`, or `None` when a file is there.
pub fn session(call: &Call, id: &str) -> Option<ExitCode> {
    let message = if crate::profile::is_foreign_id(id) {
        format!("{id}: session not managed by mesa")
    } else if !crate::profile::has_record(call, id)? {
        format!("no session {id}")
    } else {
        return None;
    };
    Some(fail(call.json, "not_found", &message))
}

/// `wholeNumber`'s plain case: ASCII digits only (a sign, a space or a fraction is the original's).
fn digits(value: &str) -> bool {
    !value.is_empty() && value.len() < 16 && value.bytes().all(|b| b.is_ascii_digit())
}

/// Whether the profile's sessions folder holds any record file.
fn has_records(call: &Call) -> Option<bool> {
    let dir = crate::profile::path(call, "sessions")?;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Some(false);
    };
    Some(
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".json")),
    )
}

/// A YAML 1.2 plain scalar that reads as a string and nothing else: a letter, then letters,
/// digits, `-` or `_`, and no word the core schema reads as null or a boolean.
fn plain_word(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && !["null", "true", "false"].contains(&text.to_lowercase().as_str())
}

/// A decimal `Number()` reads as itself and finite: digits with an optional sign and fraction.
/// Anything else (hex, exponents, blanks) is left to the original.
fn plain_number(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    let mut parts = digits.splitn(2, '.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::plain_number;

    #[test]
    fn plain_numbers_only() {
        assert!(plain_number("0.8") && plain_number("-1") && plain_number("10"));
        assert!(!plain_number("") && !plain_number("0x1") && !plain_number("1e3"));
        assert!(!plain_number(".5") && !plain_number("1.") && !plain_number(" 1"));
    }
}
