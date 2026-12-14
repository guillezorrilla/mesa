//! The profile's automation rules file (automations/rules.ts `automationRules`): read as
//! AutomationRulesSchema reads it (`read`), and `mesa automations add`: one rule checked as
//! AutomationRuleSchema checks it (automations/schema.ts), its project found, then appended under
//! the file's lock, written as writeYaml writes it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;

use crate::dispatch::Call;
use crate::output::{fail, say_data};
use crate::schema::*;

const HEADER: &str = "Mesa automations: install the scheduler explicitly to run these rules.";
const AGENT_STATES: &[&str] = &[
    "working",
    "waiting-permission",
    "waiting-question",
    "idle",
    "done",
    "failed",
];
const TRIGGERS: &[(&str, &[&str])] = &[
    ("cron", &["cron"]),
    ("file", &["file"]),
    ("state", &["state"]),
];
const ACTIONS: &[(&str, &[&str], &[&str])] = &[
    ("skill", &["skill", "args", "agent"], &["skill"]),
    ("send", &["session", "prompt"], &["session", "prompt"]),
    ("open", &["goal", "agent"], &["goal"]),
    ("refresh", &["notes", "agent"], &[]),
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // The CLI's parseDocument: a definition this reader does not take is the original's.
    let input = crate::yaml::parse(call.one("definition")?)?;
    let rule = match check(&rule_schema(), Some(&input)) {
        Ok(rule) => rule?,
        Err(issues) => return Some(invalid_config("automation", &issues)?.answer(json)),
    };
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    let name = rule["name"].as_str()?.to_owned();
    if let Err(code) = crate::projects::registered(call, rule["project"].as_str()?)? {
        return Some(code);
    }
    let file = crate::profile::path(call, "automations")?;
    let file = Path::new(&file);
    let shown = file.to_str()?.to_owned();
    // changeYaml: the rules read, the rule added, all checked again, then written.
    let outcome = crate::state::locked(file, || -> Option<Result<(), ExitCode>> {
        let mut rules = match read(file)? {
            Ok(rules) => rules,
            Err(failure) => return Some(Err(failure.answer(json))),
        };
        let lower = name.to_lowercase();
        if rules.iter().any(|r| {
            r["name"]
                .as_str()
                .is_some_and(|n| n.to_lowercase() == lower)
        }) {
            let message = format!("automation {name} already exists");
            return Some(Err(fail(json, "usage", &message)));
        }
        rules.push(rule.clone());
        let next = Value::Array(rules);
        let next = match check(&rules_schema(), Some(&next)) {
            Ok(next) => next?,
            Err(issues) => return Some(Err(invalid_config(&shown, &issues)?.answer(json))),
        };
        let text = crate::yaml_out::document(&next, Some(HEADER))?;
        crate::state::write_atomic(file, text.as_bytes(), 0o600)?;
        Some(Ok(()))
    })??;
    if let Err(code) = outcome {
        return Some(code);
    }
    let text = format!("Added {name}; install the scheduler explicitly to run rules.");
    Some(say_data(json, &rule, &text))
}

/// `readYaml(file, AutomationRulesSchema)`, none when there is no file: the rules, or core's
/// invalid_config; `None` for a file the original reads or words.
pub fn read(file: &Path) -> Option<Result<Vec<Value>, crate::output::Failure>> {
    let bytes = match std::fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Ok(Vec::new())),
        read => read.ok()?,
    };
    let read = crate::yaml::parse(&String::from_utf8(bytes).ok()?)?;
    Some(match check(&rules_schema(), Some(&read)) {
        Ok(rules) => Ok(rules?.as_array()?.clone()),
        Err(issues) => Err(invalid_config(file.to_str()?, &issues)?),
    })
}

/// AutomationRulesSchema: the rules, their names unique.
fn rules_schema() -> S {
    refine(
        list(rule_schema()),
        vec![(unique, "automation names must be unique", &[])],
    )
}

fn unique(rules: &Value) -> bool {
    let names: Vec<String> = rules
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["name"].as_str().map(str::to_lowercase))
        .collect();
    let set: std::collections::HashSet<&String> = names.iter().collect();
    set.len() == names.len()
}

fn trimmed(max: usize) -> S {
    Text {
        trim: true,
        min: 1,
        max,
    }
}

fn long() -> S {
    Text {
        trim: false,
        min: 1,
        max: 20_000,
    }
}

/// AutomationRuleSchema.
pub(crate) fn rule_schema() -> S {
    let shape = obj(vec![
        ("name", trimmed(80)),
        ("project", trimmed(usize::MAX)),
        ("enabled", def(Bool, Value::Bool(true))),
        ("when", Enum(&["cron", "file", "state"])),
        ("cron", opt(trimmed(usize::MAX))),
        (
            "file",
            opt(refine(
                trimmed(usize::MAX),
                vec![(
                    project_file,
                    "file must be a project-relative path without ..",
                    &[],
                )],
            )),
        ),
        ("state", opt(Enum(AGENT_STATES))),
        ("run", Enum(&["skill", "send", "open", "refresh"])),
        ("skill", opt(trimmed(usize::MAX))),
        ("args", opt(list(text()))),
        (
            "session",
            opt(Pattern(
                session_id,
                "Invalid string: must match pattern /^[0-9a-z]{8}$/",
            )),
        ),
        ("prompt", opt(long())),
        ("goal", opt(long())),
        ("notes", opt(Bool)),
        ("agent", opt(Enum(&["claude", "codex"]))),
        ("guardrail", Enum(&["ask", "allow"])),
    ]);
    Judges(Box::new(shape), details)
}

fn project_file(v: &Value) -> bool {
    v.as_str().is_some_and(|p| {
        git_path::port::relative_file_path(p.to_owned()).is_ok() && !p.contains('\\')
    })
}

fn session_id(s: &str) -> bool {
    s.len() == 8
        && s.bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// The superRefine: details that do not apply, those required, then the cron.
fn details(rule: &Value) -> Vec<(&'static str, String)> {
    let when = rule["when"].as_str().unwrap_or_default();
    let run = rule["run"].as_str().unwrap_or_default();
    let trigger: &[&str] = TRIGGERS.iter().find(|t| t.0 == when).map_or(&[], |t| t.1);
    let (action, required): (&[&str], &[&str]) = ACTIONS
        .iter()
        .find(|a| a.0 == run)
        .map_or((&[], &[]), |a| (a.1, a.2));
    let mut every: Vec<&'static str> = Vec::new();
    for key in TRIGGERS
        .iter()
        .flat_map(|t| t.1.iter())
        .chain(ACTIONS.iter().flat_map(|a| a.1.iter()))
    {
        if !every.contains(key) {
            every.push(key);
        }
    }
    let mut issues = Vec::new();
    for key in every {
        if rule.get(key).is_some() && !trigger.contains(&key) && !action.contains(&key) {
            issues.push((key, format!("{key} does not apply to this trigger/action")));
        }
    }
    for key in trigger.iter().chain(required) {
        if rule.get(*key).is_none() {
            issues.push((*key, format!("{key} is required")));
        }
    }
    if when == "cron"
        && let Some(cron) = rule["cron"].as_str().filter(|c| !c.is_empty())
        && !cron_ok(cron)
    {
        issues.push(("cron", "invalid five-field numeric cron".to_owned()));
    }
    issues
}

/// automations/cron.ts `cronFields` succeeds: five numeric fields of lists, ranges and steps.
fn cron_ok(expression: &str) -> bool {
    cron_fields(expression).is_some()
}

/// automations/cron.ts `cronFields`: each field's values (a weekday of 7 read as 0), none when
/// it throws.
pub fn cron_fields(expression: &str) -> Option<Vec<[bool; 60]>> {
    const LIMITS: [(u64, u64); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 7)];
    let fields: Vec<&str> = crate::schema::js_trim(expression)
        .split(crate::schema::is_js_space)
        .filter(|f| !f.is_empty())
        .collect();
    if fields.len() != 5 {
        return None;
    }
    let mut out = Vec::new();
    for (at, (field, (min, max))) in fields.iter().zip(LIMITS).enumerate() {
        let mut values = [false; 60];
        for part in field.split(',') {
            let (range, step) = match part.split_once('/') {
                Some((r, s)) => (r, Some(s)),
                None => (part, None),
            };
            let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            let num = |s: &str| s.parse::<f64>().ok();
            if step.is_some_and(|s| !digits(s)) {
                return None;
            }
            let step_n = step.and_then(num).unwrap_or(1.0);
            let (start, end) = if range == "*" {
                (Some(min as f64), Some(max as f64))
            } else {
                let (a, b) = match range.split_once('-') {
                    Some((a, b)) => (a, Some(b)),
                    None => (range, None),
                };
                if !digits(a) || b.is_some_and(|b| !digits(b)) {
                    return None;
                }
                (num(a), b.and_then(num))
            };
            let start = start?;
            let last = end.unwrap_or(if step.is_some() { max as f64 } else { start });
            if start < min as f64
                || last > max as f64
                || start > last
                || step_n < 1.0
                || step_n > (max - min + 1) as f64
            {
                return None;
            }
            let mut n = start;
            while n <= last {
                values[if at == 4 && n == 7.0 { 0 } else { n as usize }] = true;
                n += step_n;
            }
        }
        out.push(values);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crons_read_as_cron_fields_reads_them() {
        assert!(cron_ok("*/2 * * * *"));
        assert!(cron_ok(" 0,30 9-17 1-31/2 12 7 "));
        assert!(!cron_ok("* * * *"));
        assert!(!cron_ok("60 * * * *"));
        assert!(!cron_ok("5-1 * * * *"));
        assert!(!cron_ok("*/0 * * * *"));
        assert!(!cron_ok("*/61 * * * *"));
        assert!(!cron_ok("a * * * *"));
        assert!(cron_ok("5/10 * * * *"));
    }
}
