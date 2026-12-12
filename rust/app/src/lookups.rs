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
            if let Some(code) = whole_flag(call, "count") {
                return Some(code);
            }
            if call.values.given("follow") {
                return None;
            }
            // sessionChat checks the count before it reads the record.
            if call.values.value("count").and_then(whole) == Some(0) {
                return Some(usage_error(json, "count must be a whole number above 0"));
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
            // findReceipt: a receipt file named for the id may be a Moment, which the original marks.
            let moment = call.one("moment")?;
            let named = format!("-{moment}.md");
            let vault = Path::new(config["vault"].as_str()?);
            if crate::receipts::files(vault)?
                .iter()
                .any(|p| p.ends_with(&named))
            {
                return None;
            }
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
        // typeLine refuses an empty line before it looks at the caller or the record.
        "type" if is_blank(call.one("line")?) => {
            Some(usage_error(json, "nothing to type: the line is empty"))
        }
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
            // The core schema's booleans and null, and a plain word, which is a string.
            let received = match definition {
                "true" | "True" | "TRUE" | "false" | "False" | "FALSE" => "boolean",
                "null" | "Null" | "NULL" | "~" => "null",
                word if plain_word(word) => "string",
                _ => return None,
            };
            let message = format!("Invalid input: expected object, received {received}");
            let details = serde_json::json!({"issues": [{"path": "", "message": &message}]});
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
            Some(match vault_absent(vault, path)? {
                Err(why) => usage_error(json, &format!("vault path {path} is {why}")),
                Ok(()) => fail(json, "not_found", &format!("no item at {path} in {vault}")),
            })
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
        // requireTty, before the command looks at anything.
        "view"
            if !call.values.given("app")
                && !std::io::IsTerminal::is_terminal(&std::io::stdin()) =>
        {
            Some(usage_error(
                json,
                "not a terminal: run this in one, or use mesa view --app",
            ))
        }
        // saveSummary: a read-only run, then whom it is for; outside a window, with no --session,
        // nobody.
        "vault save summary"
            if !call.values.given("session")
                && crate::profile::window_id().is_none()
                && std::env::var_os("MESA_VAULT_READ_ONLY").is_none_or(|v| v.is_empty()) =>
        {
            Some(usage_error(
                json,
                "pass --session, or save it from that session",
            ))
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

/// Whether the profile's sessions folder holds any record file.
pub fn has_records(call: &Call) -> Option<bool> {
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

/// outOfScope, then readVaultItem's listing, for a path with nothing there: `Err(why)` for one out
/// of scope, `Ok` for one in scope that no item can be. `None` when something is there, or on the
/// way through a link, which the original judges.
fn vault_absent(vault: &str, path: &str) -> Option<Result<(), &'static str>> {
    const INTERNALS: [&str; 5] = [".obsidian", ".mesa", ".trash", ".git", ".ds_store"];
    let parts: Vec<&str> = path.split('/').collect();
    if path.starts_with('/') || parts.contains(&"..") {
        return Some(Err("outside the vault"));
    }
    // resolve(vault, path) is the vault itself: an empty path, or only `.` parts.
    if parts.iter().all(|p| p.is_empty() || *p == ".") {
        return Some(Err("outside the vault"));
    }
    if parts
        .iter()
        .any(|p| INTERNALS.contains(&p.to_lowercase().as_str()))
    {
        return Some(Err("a vault internal"));
    }
    let root = Path::new(vault);
    if !std::fs::symlink_metadata(root).ok()?.is_dir() {
        return None;
    }
    // Every part that exists must be a plain folder, and the last must not exist.
    let mut at = root.to_path_buf();
    let named: Vec<&str> = parts
        .into_iter()
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    for (i, part) in named.iter().enumerate() {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Err(_) => return Some(Ok(())),
            Ok(meta) if meta.is_dir() && i + 1 < named.len() => {}
            Ok(_) => return None,
        }
    }
    None
}

/// A line `typeable` leaves only whitespace in (ASCII only; any other character is the original's).
fn is_blank(line: &str) -> bool {
    line.bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
}

/// `wholeNumber` in the CLI: trimmed, only digits, and a safe integer.
fn whole(value: &str) -> Option<u64> {
    let trimmed = crate::schema::js_trim(value);
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<u64>().ok().filter(|n| *n < (1 << 53))
}

/// The CLI's usage error for a `--<flag>` that is no whole number; none when it is, or not given.
fn whole_flag(call: &Call, flag: &str) -> Option<ExitCode> {
    let value = call.values.value(flag)?;
    whole(value).is_none().then(|| {
        usage_error(
            call.json,
            &format!("--{flag} must be a whole number, not {value}"),
        )
    })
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
pub(crate) fn plain_number(value: &str) -> bool {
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
