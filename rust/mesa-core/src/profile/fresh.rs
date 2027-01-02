//! A profile's lists before anything is saved in them, and the lists that read one state file
//! (core's profilePaths): prompts, the phone's queue, automations. With the file absent core
//! answers an empty list. A command no module answers is cli/unanswered.rs's error.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::automations::words::listed;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// The answer for `call`, or `None` for a command no module here ports.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let path = |key: &str| crate::profile::context::path_of(call, key);
    // These open the profile (ctx.open()) first.
    let opens = [
        "prompts",
        "queue list",
        "grid",
        "automations list",
        "automations tick",
    ];
    if opens.contains(&call.name.as_str())
        && let Err(code) = crate::profile::config::loaded(call)
    {
        return Some(code);
    }
    let (data, text) = match call.name.as_str() {
        // prompts.ts: `promptsService.list`, each name on its line.
        "prompts" => {
            let file = path("prompts");
            let Some(list) = crate::profile::prompts::list(Path::new(&file)) else {
                return Some(unread(Path::new(&file)).answer(call.json));
            };
            let names: Vec<&str> = list
                .iter()
                .map(|p| p["name"].as_str().unwrap_or_default())
                .collect();
            let text = names.join("\n");
            (Value::Array(list), text)
        }
        // queue.ts `queueList`: phoneQueue's `list(session)`.
        "queue list" => {
            let held = match crate::sessions::input::queue::listed(call) {
                Ok(held) => held,
                Err(message) => {
                    return Some(crate::cli::output::fail(
                        call.json,
                        "invalid_config",
                        &message,
                    ));
                }
            };
            let session = call.one("session");
            let data: Vec<Value> = held
                .into_iter()
                .filter(|m| session.is_none_or(|s| m["session"] == s))
                .collect();
            let lines: Vec<String> = data
                .iter()
                .map(|m| {
                    let s = |k: &str| m[k].as_str().unwrap_or_default();
                    let error = m["error"]
                        .as_str()
                        .filter(|e| !e.is_empty())
                        .map(|e| {
                            if m["uncertain"] == true {
                                format!(" ({e})")
                            } else {
                                format!(" (not sent: {e})")
                            }
                        })
                        .unwrap_or_default();
                    format!(
                        "{} {} {}{error}\n  {}",
                        s("id"),
                        s("session"),
                        s("at"),
                        s("text")
                    )
                })
                .collect();
            let text = if lines.is_empty() {
                "nothing queued".to_owned()
            } else {
                lines.join("\n")
            };
            (Value::Array(data), text)
        }
        // profile/config.rs loads grid.groups only when it is empty.
        "grid" => (json!([]), "no grid groups".into()),
        // rules.ts `automationsList`: each rule in words (describe.ts).
        "automations list" => {
            let mut rules = match rules(&path("automations")) {
                Ok(rules) => rules,
                Err(failure) => return Some(failure.answer(call.json)),
            };
            if call.json
                && rules
                    .iter()
                    .any(|r| r.get("monitor").is_some() && r["when"] == "cron")
            {
                let ledger = match crate::automations::scheduler::ledger(Path::new(&path(
                    "automationState",
                ))) {
                    Ok(ledger) => ledger,
                    Err(e) => return Some(e.answer(call.json)),
                };
                let bots = match crate::bots::store::list(call) {
                    Ok(bots) => bots,
                    Err(e) => return Some(e.answer(call.json)),
                };
                for rule in &mut rules {
                    if let Some(bot) = bots.iter().find(|b| b["name"] == rule["bot"]) {
                        crate::automations::monitor::checks::describe(rule, bot, &ledger);
                    }
                }
            }
            let lines: Vec<String> = rules.iter().map(listed).collect();
            let text = if lines.is_empty() {
                "No automations.".to_owned()
            } else {
                lines.join("\n")
            };
            (Value::Array(rules), text)
        }
        "automations tick" => {
            // First, as it can take minutes and the rules are then read as they are after it.
            crate::bots::memory::upkeep::scheduled(call);
            crate::bots::look_around::look::scheduled(call);
            // A proposals file that does not read stops no rule: mesa bots proposals says why.
            let _ = crate::bots::proposals::store::expire(call);
            let rules = rules(&path("automations")).and_then(|mut rules| {
                // Failing here keeps the asks that wait: a tick without these rules cancels them.
                let mut bots = crate::bots::store::list(call)?;
                crate::bots::waits::due::prune(call, &mut bots);
                let held = crate::bots::advisor::advises::reviews(call, &mut rules, &bots)?;
                rules.extend(bots.iter().flat_map(crate::bots::asks::settings::rules));
                rules.extend(bots.iter().flat_map(crate::bots::waits::due::rules));
                Ok((rules, held, bots))
            });
            let (rules, held, bots) = match rules {
                Ok(rules) => rules,
                Err(failure) => return Some(failure.answer(call.json)),
            };
            return crate::automations::tick::answer(call, &rules, &held, &bots);
        }
        // prs/voice.ts `reviewVoice`: no file is no voice.
        "prs voice" => {
            let path = path("prVoice");
            let voice = match crate::shared::text_file::read(&path, "review voice") {
                Ok(text) => Some(crate::shared::formats::schema::js_trim(&text).to_owned())
                    .filter(|t| !t.is_empty()),
                Err(("not_found", _)) => None,
                Err((code, message)) => {
                    return Some(crate::cli::output::fail(call.json, code, &message));
                }
            };
            match voice {
                Some(text) => (
                    json!({"path": path, "text": text}),
                    format!("{path}\n\n{text}"),
                ),
                None => {
                    let text = format!("No review voice: create {path} to set one");
                    (json!({"path": path, "text": Value::Null}), text)
                }
            }
        }
        // A command no module answers: cli/unanswered.rs says so.
        _ => return None,
    };
    Some(say_data(call.json, &data, &text))
}

/// `readYaml(file, AutomationRulesSchema)`: the rules, none without a file, or core's error.
fn rules(file: &str) -> Result<Vec<Value>, Failure> {
    let file = Path::new(file);
    crate::automations::rules::read(file).unwrap_or_else(|| Err(unread(file)))
}

/// What core's readJson or readYaml throws for a state file a reader here declines: the read's
/// error in Node's words, a YAML file's own error, else the file's invalid_config.
pub fn unread(file: &Path) -> Failure {
    let text = match crate::shared::state::read_text(file) {
        Ok(text) => text,
        Err(failure) => return failure,
    };
    let yaml = file.extension().is_some_and(|e| e == "yaml" || e == "yml");
    if yaml && let Err(failure) = crate::shared::formats::yaml::read(file, &text) {
        return failure;
    }
    let shown = file.display();
    if !yaml && crate::shared::formats::js_json::parse(&text).is_some_and(|v| v.is_none()) {
        return Failure::new("invalid_config", format!("{shown}: not valid JSON"));
    }
    Failure::new("invalid_config", format!("{shown}: (root): Invalid input"))
}

/// What readdirSync throws for a folder `dir` a reader here could not list, in Node's words.
pub fn unlisted(dir: &Path) -> Failure {
    let e = std::fs::read_dir(dir)
        .err()
        .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
    Failure::internal(crate::shared::state::node_error(
        &e,
        "scandir",
        &dir.display().to_string(),
    ))
}

/// What core's changeJson (or a store's update) of `file` throws when the change here gives up:
/// the lock another mesa holds (withFileLock's lockedBy, `what` the file's name), the write that was
/// refused, else what its read throws.
pub fn unchanged(file: &Path) -> Failure {
    let lock = std::path::PathBuf::from(format!("{}.lock", file.display()));
    if lock.exists() {
        let what = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return crate::shared::state::locked_by(&what, &lock, &what);
    }
    if let Some(refused) = refused(file) {
        return Failure::internal(refused);
    }
    unread(file)
}

/// Why nothing can be written beside `file`, in the system's words: its lock and its next text
/// both start as a new file there.
fn refused(file: &Path) -> Option<String> {
    let probe = format!("{}.{}.check", file.display(), std::process::id());
    let shown = file.display().to_string();
    match std::fs::File::create(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            None
        }
        Err(e) => Some(crate::shared::state::node_error(&e, "open", &shown)),
    }
}

/// Whether `dir` holds a file at any depth; an unreadable folder counts as holding one.
pub fn has_files(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        Ok(entries) => entries.into_iter().any(|e| {
            e.map_or(true, |e| {
                e.file_type()
                    .map_or(true, |t| !t.is_dir() || has_files(&e.path()))
            })
        }),
    }
}
