//! A profile's lists before anything is saved in them, and the lists that read one state file
//! (core's profilePaths): prompts, the phone's queue, automations. With the file absent core
//! answers an empty list. A command no module answers is cli/unanswered.rs's error.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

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

/// automations/describe.ts `describeAutomation` as `automationsList` prints a rule.
fn listed(rule: &Value) -> String {
    let s = |k: &str| rule[k].as_str().unwrap_or_default();
    let when = when_words(rule);
    let action = match s("run") {
        "skill" => format!("run skill {}", s("skill")),
        "send" => format!("message session {}", s("session")),
        "open" => "open a session".to_owned(),
        "ask" => match rule.get("monitor") {
            Some(monitor) => format!(
                "ask {} to check {}",
                s("bot"),
                crate::automations::monitor::names(monitor)
            ),
            None => format!("ask {}", s("bot")),
        },
        _ => "refresh sources".to_owned(),
    };
    let agent = Some(s("agent"))
        .filter(|a| !a.is_empty())
        .map(|a| format!(" with {}", crate::agents::command::label(a)))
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
        "{} ({}, {enabled}): {when}, {action}{agent}, {guardrail}",
        s("name"),
        s("project")
    )
}

/// When `rule` fires, in words.
pub(crate) fn when_words(rule: &Value) -> String {
    let s = |k: &str| rule[k].as_str().unwrap_or_default();
    match s("when") {
        "cron" => cron_words(s("cron")),
        "file" => format!("When {} changes", s("file")),
        "asked" => format!("When someone asks {}", s("bot")),
        "once" => "Once".to_owned(),
        "pr" => pr_words(s("pr"), s("project")) + &limit_words(rule) + &again_words(s("again")),
        "ticket" if rule.get("changes").is_some() => {
            format!("{} if tickets changed", cron_words(s("changes")))
        }
        "ticket" if rule.get("savedView").is_some() => {
            format!("When a new ticket appears in {}", s("savedView"))
        }
        "ticket" => ticket_words(rule["view"].as_str(), s("project")),
        _ => format!("When a session becomes {}", s("state")),
    }
}

/// describe.ts `prWords`: a pull request event in `project`, in words.
fn pr_words(event: &str, project: &str) -> String {
    match event {
        "opened" => format!("When a pull request opens in {project}"),
        "check-failed" => format!("When a check fails on a pull request in {project}"),
        "checks-passed" => format!("When the checks of a pull request in {project} pass"),
        "review-asked" => format!("When a pull request in {project} asks for your review"),
        "review" => format!("When a pull request in {project} gets a review"),
        "conflicted" => format!("When a pull request in {project} gets conflicts"),
        "merged" => format!("When a pull request merges in {project}"),
        "released" => format!("When {project} has a new release or tag"),
        _ => format!("When a pull request in {project} gets a comment"),
    }
}

/// describe.ts `limitWords`: the pull requests a rule is limited to, in words.
fn limit_words(rule: &Value) -> String {
    let limits = [("author", "by"), ("label", "labelled"), ("into", "into")];
    let limits = limits.iter().filter_map(|(key, word)| {
        let limit = rule[key].as_str()?;
        Some(format!("{word} {limit}"))
    });
    match limits.collect::<Vec<_>>().join(", ") {
        none if none.is_empty() => none,
        limits => format!(" ({limits})"),
    }
}

/// describe.ts `againWords`: the later looks of a rule, `2,8,24`, in words.
fn again_words(hours: &str) -> String {
    match hours.rsplit_once(',') {
        _ if hours.is_empty() => String::new(),
        Some((first, last)) => {
            let first = first.replace(',', ", ");
            format!(", and again {first} and {last} hours later")
        }
        None if hours == "1" => ", and again 1 hour later".to_owned(),
        None => format!(", and again {hours} hours later"),
    }
}

/// describe.ts `ticketWords`: a new ticket in `project`'s views, in words.
fn ticket_words(view: Option<&str>, project: &str) -> String {
    match view {
        Some(view) => format!("When a new ticket appears in {project}'s {view} view"),
        None => format!("When a new ticket appears in {project}'s followed views"),
    }
}

/// describe.ts `dayTime`: a time of the day as the app says every other one, 9:00 AM.
fn day_time(hour: &str, minute: &str) -> String {
    let hour = hour.parse::<u64>().unwrap_or(0);
    let half = if hour % 24 < 12 { "AM" } else { "PM" };
    let of_twelve = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    format!("{of_twelve}:{minute:0>2} {half}")
}

/// describe.ts `cronWords`: a cron schedule's common shapes in words, else its expression.
fn cron_words(expression: &str) -> String {
    let parts: Vec<&str> = crate::shared::formats::schema::js_trim(expression)
        .split_whitespace()
        .collect();
    let at = |i: usize| parts.get(i).copied();
    let (minute, hour, weekday) = (
        at(0).unwrap_or(""),
        at(1).unwrap_or(""),
        at(4).unwrap_or(""),
    );
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if parts.get(2..) == Some(&["1", "*", "*"][..]) && number(hour) && number(minute) {
        return format!("On the first of every month at {}", day_time(hour, minute));
    }
    if at(2) == Some("*") && at(3) == Some("*") {
        if matches!(weekday, "1-5" | "0,6") && (hour == "*" || hour.starts_with("*/")) {
            let interval = cron_words(&format!("{minute} {hour} * * *"));
            if !interval.starts_with("On cron") {
                let days = if weekday == "1-5" {
                    "weekdays"
                } else {
                    "weekends"
                };
                return format!("{interval} on {days}");
            }
        }
        if hour == "*" && weekday == "*" {
            if minute == "*" {
                return "Every minute".into();
            }
            if let Some(n) = minute.strip_prefix("*/").filter(|n| number(n)) {
                return format!("Every {n} minutes");
            }
            if number(minute) {
                return format!("Every hour at :{minute:0>2}");
            }
        }
        if minute == "0"
            && weekday == "*"
            && let Some(n) = hour.strip_prefix("*/").filter(|n| number(n))
        {
            return format!("Every {n} hours");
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
            return format!("{days} at {}", day_time(hour, minute));
        }
    }
    format!("On cron {expression}")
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

#[cfg(test)]
mod tests {
    use super::cron_words;

    #[test]
    fn cron_words_reads_the_common_shapes() {
        assert_eq!(cron_words("* * * * *"), "Every minute");
        assert_eq!(cron_words("*/5 * * * *"), "Every 5 minutes");
        assert_eq!(cron_words("7 * * * *"), "Every hour at :07");
        assert_eq!(cron_words("0 */6 * * *"), "Every 6 hours");
        assert_eq!(cron_words("30 9 * * 1-5"), "Weekdays at 9:30 AM");
        assert_eq!(cron_words("0 8 * * 7"), "Sundays at 8:00 AM");
        assert_eq!(
            cron_words("0 9 1 * *"),
            "On the first of every month at 9:00 AM"
        );
        assert_eq!(cron_words("5 0 * * *"), "Every day at 12:05 AM");
        assert_eq!(cron_words("30 12 * * *"), "Every day at 12:30 PM");
        assert_eq!(cron_words("0 8 1 2 *"), "On cron 0 8 1 2 *");
    }
}
