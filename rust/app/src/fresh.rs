//! A profile's lists before anything is saved in them, and the lists that read one state file
//! (core's profilePaths): prompts, the phone's queue, automations. With the file absent core
//! answers an empty list. A command not ported here goes to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, say_data};

/// The answer for `call`, or `None` for a command no module here ports.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let flagged = |names: &[&str]| names.iter().any(|n| call.values.given(n));
    let path = |key: &str| crate::profile::path_of(call, key);
    // These open the profile (ctx.open()) first.
    let opens = [
        "prompts",
        "queue list",
        "grid",
        "automations list",
        "automations tick",
    ];
    if opens.contains(&call.name.as_str())
        && let Err(code) = crate::config::loaded(call)
    {
        return Some(code);
    }
    let (data, text) = match call.name.as_str() {
        // prompts.ts: `promptsService.list`, each name on its line.
        "prompts" => {
            let file = path("prompts");
            let Some(list) = crate::prompts::list(Path::new(&file)) else {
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
            let file = Path::new(&path("root")).join("phone-queue.json");
            let held = match crate::phone_queue::all(&file) {
                Ok(held) => held,
                Err(message) => {
                    return Some(crate::output::fail(call.json, "invalid_config", &message));
                }
            };
            let session = call.one("session");
            let data: Vec<Value> = held
                .into_iter()
                .filter(|m| session.is_none_or(|s| m["session"] == s))
                .map(|mut m| {
                    if let Some(m) = m.as_object_mut() {
                        m.remove("yes");
                        m.insert("from".into(), json!("phone"));
                    }
                    m
                })
                .collect();
            let lines: Vec<String> = data
                .iter()
                .map(|m| {
                    let s = |k: &str| m[k].as_str().unwrap_or_default();
                    let error = m["error"]
                        .as_str()
                        .filter(|e| !e.is_empty())
                        .map(|e| format!(" (not sent: {e})"))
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
        // config.rs loads grid.groups only when it is empty.
        "grid" => (json!([]), "no grid groups".into()),
        // rules.ts `automationsList`: each rule in words (describe.ts).
        "automations list" => {
            let rules = match rules(&path("automations")) {
                Ok(rules) => rules,
                Err(failure) => return Some(failure.answer(call.json)),
            };
            let lines: Vec<String> = rules.iter().map(listed).collect();
            let text = if lines.is_empty() {
                "No automations.".to_owned()
            } else {
                lines.join("\n")
            };
            (Value::Array(rules), text)
        }
        // No scheduler installed, or no enabled rule: the tick is inert once the rules and the
        // ledger read (its text is the data as YAML).
        "automations tick" => {
            let rules = match rules(&path("automations")) {
                Ok(rules) => rules,
                Err(failure) => return Some(failure.answer(call.json)),
            };
            let enabled = rules.iter().any(|r| r["enabled"] == true);
            let ledger = path("automationState");
            let Some(installed) = crate::scheduler::installed(call) else {
                return Some(unread(Path::new(&ledger)).answer(call.json));
            };
            if installed && enabled {
                return crate::automations_tick::answer(call, &rules);
            }
            (
                json!({"inert": true, "runs": []}),
                "inert: true\nruns: []".into(),
            )
        }
        "ports" if call.one("session").is_none() && empty_dir(call) => (
            json!({"ports": []}),
            "no session printed a local URL".into(),
        ),
        "diagnostics" if !flagged(&["session", "agent", "event", "limit"]) && empty_dir(call) => (
            json!({"events": [], "total": 0, "limit": 100}),
            "no local hook events match".into(),
        ),
        // prs/voice.ts `reviewVoice`: no file is no voice.
        "prs voice" => {
            let path = path("prVoice");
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
        // A command no module ports yet (sessions in ports or diagnostics, prs drafts, resume
        // and the rest the inventory lists): the original's.
        _ => return None,
    };
    Some(say_data(call.json, &data, &text))
}

/// `readYaml(file, AutomationRulesSchema)`: the rules, none without a file, or core's error.
fn rules(file: &str) -> Result<Vec<Value>, Failure> {
    let file = Path::new(file);
    crate::automation_rules::read(file).unwrap_or_else(|| Err(unread(file)))
}

/// automations/describe.ts `describeAutomation` as `automationsList` prints a rule.
fn listed(rule: &Value) -> String {
    let s = |k: &str| rule[k].as_str().unwrap_or_default();
    let when = match s("when") {
        "cron" => cron_words(s("cron")),
        "file" => format!("When {} changes", s("file")),
        _ => format!("When a session becomes {}", s("state")),
    };
    let action = match s("run") {
        "skill" => format!("run skill {}", s("skill")),
        "send" => format!("message session {}", s("session")),
        "open" => "open a session".to_owned(),
        _ => "refresh sources".to_owned(),
    };
    let agent = Some(s("agent"))
        .filter(|a| !a.is_empty())
        .map(|a| format!(" with {}", crate::agent_command::label(a)))
        .unwrap_or_default();
    let guardrail = if s("guardrail") == "ask" {
        "asks first"
    } else {
        "runs without asking"
    };
    let enabled = if rule["enabled"] == true {
        "enabled"
    } else {
        "disabled"
    };
    format!(
        "{} ({}, {enabled}): {when}: {action}{agent}, {guardrail}",
        s("name"),
        s("project")
    )
}

/// describe.ts `cronWords`: a cron schedule's common shapes in words, else its expression.
fn cron_words(expression: &str) -> String {
    let parts: Vec<&str> = crate::schema::js_trim(expression)
        .split_whitespace()
        .collect();
    let at = |i: usize| parts.get(i).copied();
    let (minute, hour, weekday) = (
        at(0).unwrap_or(""),
        at(1).unwrap_or(""),
        at(4).unwrap_or(""),
    );
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let two = |s: &str| format!("{s:0>2}");
    if at(2) == Some("*") && at(3) == Some("*") {
        if hour == "*" && weekday == "*" {
            if minute == "*" {
                return "Every minute".into();
            }
            if let Some(n) = minute.strip_prefix("*/").filter(|n| number(n)) {
                return format!("Every {n} minutes");
            }
            if number(minute) {
                return format!("Every hour at :{}", two(minute));
            }
        }
        const DAYS: [&str; 7] = [
            "Sundays",
            "Mondays",
            "Tuesdays",
            "Wednesdays",
            "Thursdays",
            "Fridays",
            "Saturdays",
        ];
        let days = match weekday {
            "*" => Some("Every day"),
            "1-5" => Some("Weekdays"),
            "0,6" => Some("Weekends"),
            w if number(w) => Some(DAYS[(w.parse::<f64>().unwrap_or(0.0) % 7.0) as usize]),
            _ => None,
        };
        if let Some(days) = days
            && number(minute)
            && number(hour)
        {
            return format!("{days} at {}:{}", two(hour), two(minute));
        }
    }
    format!("On cron {expression}")
}

/// What core's readJson or readYaml throws for a state file a reader here declines: the read's
/// error in Node's words, a YAML file's own error, else the file's invalid_config.
pub fn unread(file: &Path) -> Failure {
    let text = match crate::state::read_text(file) {
        Ok(text) => text,
        Err(failure) => return failure,
    };
    let yaml = file.extension().is_some_and(|e| e == "yaml" || e == "yml");
    if yaml && let Err(failure) = crate::yaml::read(file, &text) {
        return failure;
    }
    let shown = file.display();
    if !yaml && crate::js_json::parse(&text).is_some_and(|v| v.is_none()) {
        return Failure::new("invalid_config", format!("{shown}: not valid JSON"));
    }
    Failure::new("invalid_config", format!("{shown}: (root): Invalid input"))
}

/// What readdirSync throws for a folder `dir` a reader here could not list, in Node's words.
pub fn unlisted(dir: &Path) -> Failure {
    let e = std::fs::read_dir(dir)
        .err()
        .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
    Failure::internal(crate::state::node_error(
        &e,
        "scandir",
        &dir.display().to_string(),
    ))
}

/// What core's changeJson (or a store's update) of `file` throws when the change here gives up:
/// the lock another mesa holds (withFileLock's lockedBy, `what` the file's name), else what its
/// read throws.
pub fn unchanged(file: &Path) -> Failure {
    let lock = std::path::PathBuf::from(format!("{}.lock", file.display()));
    if lock.exists() {
        let what = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return crate::state::locked_by(&what, &lock, &what);
    }
    unread(file)
}

/// Whether the sessions folder is absent or holds nothing; one that does not list holds some.
fn empty_dir(call: &Call) -> bool {
    let dir = crate::profile::path_of(call, "sessions");
    match std::fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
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

#[cfg(test)]
mod tests {
    use super::cron_words;

    #[test]
    fn cron_words_reads_the_common_shapes() {
        assert_eq!(cron_words("* * * * *"), "Every minute");
        assert_eq!(cron_words("*/5 * * * *"), "Every 5 minutes");
        assert_eq!(cron_words("7 * * * *"), "Every hour at :07");
        assert_eq!(cron_words("30 9 * * 1-5"), "Weekdays at 09:30");
        assert_eq!(cron_words("0 8 * * 7"), "Sundays at 08:00");
        assert_eq!(cron_words("0 8 1 * *"), "On cron 0 8 1 * *");
    }
}
