//! A profile's lists before anything is saved in them: each command here reads one state file or
//! folder (core's profilePaths), and with it absent core answers an empty list. A file that is
//! there, a filter flag or argument, or a config that does not load goes to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

/// The answer for `call` when what it reads is absent, or `None`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let flagged = |names: &[&str]| names.iter().any(|n| call.values.given(n));
    let absent = |key: &str| Some(!Path::new(&crate::profile::path(call, key)?).exists());
    let (data, text) = match call.name.as_str() {
        // These open the profile (ctx.open()) first.
        "prompts" | "queue list" | "grid" | "tickets views" | "automations list"
        | "automations tick" => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            match call.name.as_str() {
                "prompts" if absent("prompts")? => (json!([]), String::new()),
                "queue list" if call.one("session").is_none() => {
                    let root = crate::profile::path(call, "root")?;
                    if Path::new(&root).join("phone-queue.json").exists() {
                        return None;
                    }
                    (json!([]), "nothing queued".into())
                }
                // config.rs loads grid.groups only when it is empty.
                "grid" => (json!([]), "no grid groups".into()),
                "tickets views" if absent("tickets")? => (json!([]), "No ticket views.".into()),
                "automations list" if absent("automations")? => {
                    (json!([]), "No automations.".into())
                }
                // No scheduler installed, or no enabled rule: the tick is inert once the rules and
                // the ledger read (its text is the data as YAML).
                "automations tick" => {
                    let file = crate::profile::path(call, "automations")?;
                    let rules = match crate::automation_rules::read(Path::new(&file))? {
                        Ok(rules) => rules,
                        Err(failure) => return Some(failure.answer(call.json)),
                    };
                    let enabled = rules.iter().any(|r| r["enabled"] == true);
                    let installed = match crate::scheduler::installed(call)? {
                        Ok(installed) => installed,
                        Err(failure) => return Some(failure.answer(call.json)),
                    };
                    if installed && enabled {
                        return crate::automations_tick::answer(call, &rules);
                    }
                    (
                        json!({"inert": true, "runs": []}),
                        "inert: true\nruns: []".into(),
                    )
                }
                _ => return None,
            }
        }
        "decisions log" if !flagged(&["session", "days"]) && absent("decisionLog")? => {
            (json!([]), "no decisions logged in this period".into())
        }
        "ports" if call.one("session").is_none() && empty_dir(call)? => (
            json!({"ports": []}),
            "no session printed a local URL".into(),
        ),
        "diagnostics" if !flagged(&["session", "agent", "event", "limit"]) && empty_dir(call)? => (
            json!({"events": [], "total": 0, "limit": 100}),
            "no local hook events match".into(),
        ),
        // prs/voice.ts `reviewVoice`: no file is no voice.
        "prs voice" => {
            let path = crate::profile::path(call, "prVoice")?;
            let voice = match crate::text_file::read(&path, "review voice") {
                Ok(text) => {
                    Some(crate::schema::js_trim(&text).to_owned()).filter(|t| !t.is_empty())
                }
                Err(("not_found", _)) => None,
                Err((code, message)) => {
                    return Some(crate::output::fail(call.json, code, &message));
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
        _ => return None,
    };
    Some(say_data(call.json, &data, &text))
}

/// Whether the sessions folder is absent or holds nothing.
fn empty_dir(call: &Call) -> Option<bool> {
    let dir = crate::profile::path(call, "sessions")?;
    Some(match std::fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => return None,
    })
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
