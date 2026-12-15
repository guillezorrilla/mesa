//! The profile's automation rules file (automations/rules.ts `automationRules`): read as
//! AutomationRulesSchema reads it (`read`), and `mesa automations add`: one rule checked as
//! AutomationRuleSchema checks it (automations/schema.ts), its project found, then appended under
//! the file's lock, written as writeYaml writes it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::sessions::record::store::GENERAL_PROJECT;
use crate::shared::schema::*;
use crate::shared::yaml_list::parsed;

const HEADER: &str = "Mesa automations: install the scheduler explicitly to run these rules.";
const AGENT_STATES: &[&str] = &[
    "working",
    "waiting-permission",
    "waiting-question",
    "idle",
    "done",
    "failed",
];
/// Each trigger's details, and those it requires.
const TRIGGERS: &[(&str, &[&str], &[&str])] = &[
    ("cron", &["cron"], &["cron"]),
    ("file", &["file"], &["file"]),
    ("state", &["state"], &["state"]),
    ("pr", &["pr"], &["pr"]),
    ("ticket", &["view"], &[]),
];
const ACTIONS: &[(&str, &[&str], &[&str])] = &[
    ("skill", &["skill", "args", "agent"], &["skill"]),
    ("send", &["session", "prompt"], &["session", "prompt"]),
    ("open", &["goal", "agent"], &["goal"]),
    ("refresh", &["notes", "agent"], &[]),
    ("ask", &["bot", "prompt"], &["bot", "prompt"]),
];

/// `mesa automations add`: the CLI's parseDocument, then rules.ts `add`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(add(call).unwrap_or_else(|code| code))
}

fn add(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let mut input = crate::shared::yaml::caught(call.arg("definition"))
        .map_err(|_| usage_error(json, "automation definition is not valid YAML"))?;
    if input["run"] == "ask" {
        for_bot(call, &mut input).map_err(|f| f.answer(json))?;
    }
    let rule = parsed(&rule_schema(), &input, "automation").map_err(|f| f.answer(json))?;
    crate::profile::config::loaded(call)?;
    let name = rule["name"].as_str().unwrap_or_default().to_owned();
    let project = rule["project"].as_str().unwrap_or_default();
    // A bot of no project runs in General, whose sessions and clock a rule can watch too.
    let general = project == GENERAL_PROJECT
        && rule["run"] == "ask"
        && (rule["when"] == "cron" || rule["when"] == "state");
    if !general {
        crate::projects::registry::registered(call, project)?;
    }
    if let Some(view) = rule["view"].as_str() {
        followed_view(call, project, view).map_err(|f| f.answer(json))?;
    }
    let file = crate::profile::context::path_of(call, "automations");
    update(Path::new(&file), |rules| {
        let lower = name.to_lowercase();
        if rules.iter().any(|r| {
            r["name"]
                .as_str()
                .is_some_and(|n| n.to_lowercase() == lower)
        }) {
            let message = format!("automation {name} already exists");
            return Err(Failure::new("usage", message));
        }
        rules.push(rule.clone());
        Ok(())
    })
    .map_err(|f| f.answer(json))?;
    let text = format!("Added {name}; install the scheduler explicitly to run rules.");
    Ok(say_data(json, &rule, &text))
}

/// What a bot's rule takes from its bot: its name as the bot spells it, its project when none is
/// given, and no question before a run, as bots start trusted.
fn for_bot(call: &Call, rule: &mut Value) -> Result<(), Failure> {
    let Some(name) = rule["bot"].as_str().map(str::to_owned) else {
        return Ok(());
    };
    let bot = crate::bots::store::get(call, &name)?;
    rule["bot"] = bot["name"].clone();
    if rule.get("project").is_none() {
        rule["project"] = bot["project"].as_str().unwrap_or(GENERAL_PROJECT).into();
    }
    if rule.get("guardrail").is_none() {
        rule["guardrail"] = "allow".into();
    }
    Ok(())
}

/// The rules that ask the bot `name`.
pub(crate) fn of_bot(call: &Call, name: &str) -> Result<Vec<Value>, Failure> {
    let file = crate::profile::context::path_of(call, "automations");
    let mut rules = rules(Path::new(&file))?;
    rules.retain(|r| r["bot"] == name);
    Ok(rules)
}

/// `change` made to each rule of the bot `name`: how many there are.
fn change_of_bot(call: &Call, name: &str, change: impl Fn(&mut Value)) -> Result<usize, Failure> {
    if of_bot(call, name)?.is_empty() {
        return Ok(0);
    }
    let file = crate::profile::context::path_of(call, "automations");
    update(Path::new(&file), |rules| {
        let own = rules.iter_mut().filter(|r| r["bot"] == name);
        Ok(own.map(change).count())
    })
}

/// Every rule of the bot `name` turned off: how many it has.
pub(crate) fn disable_of_bot(call: &Call, name: &str) -> Result<usize, Failure> {
    change_of_bot(call, name, |rule| rule["enabled"] = Value::Bool(false))
}

/// The rules of the bot `was` follow it to its new name, and so do their waiting runs.
/// shortcut: a pull request or ticket that arrives between the last tick and the rename is taken
/// as seen; carry the observations over if a rename ever loses one.
pub(crate) fn rename_bot(call: &Call, was: &str, now: &str) -> Result<(), Failure> {
    if change_of_bot(call, was, |rule| rule["bot"] = now.into())? == 0 {
        return Ok(());
    }
    let file = crate::profile::context::path_of(call, "automationState");
    let file = Path::new(&file);
    if !file.exists() {
        return Ok(());
    }
    crate::automations::scheduler::update_runs(file, |ledger| {
        let runs = ledger.get_mut("runs").and_then(Value::as_array_mut);
        for run in runs.into_iter().flatten() {
            let waits = run["status"] == "queued" || run["status"] == "pending";
            if waits && run["rule"]["bot"] == was {
                run["rule"]["bot"] = now.into();
            }
        }
    })
    .ok_or_else(|| crate::automations::scheduler::refusal(file))
}

/// The projects the `enabled` rules on trigger `when` name, each once, in their order.
pub fn projects_of<'a>(enabled: &[&'a Value], when: &str) -> Vec<&'a str> {
    let mut projects: Vec<&str> = Vec::new();
    for rule in enabled.iter().filter(|r| r["when"] == when) {
        if let Some(p) = rule["project"].as_str()
            && !projects.contains(&p)
        {
            projects.push(p);
        }
    }
    projects
}

/// A ticket rule's `view`: one its project follows and its tracker reads.
fn followed_view(call: &Call, project: &str, view: &str) -> Result<(), Failure> {
    let tickets = crate::tickets::views::loaded(call)?;
    let (_, views) = crate::tickets::views::read_views(&tickets, project);
    let same =
        |v: &Value| crate::tickets::views::same(v["name"].as_str().unwrap_or_default(), view);
    if views.iter().any(same) {
        return Ok(());
    }
    let message = format!("{project} follows no ticket view {view}; see mesa tickets follow");
    Err(Failure::new("usage", message))
}

/// `automations remove`, `enable` and `disable` (rules.ts `remove`, `setEnabled`): the rule
/// named, case and outer spaces aside, taken out or switched under the file's lock.
pub fn change(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    crate::profile::config::loaded(call)?;
    let name = call.arg("name");
    let file = crate::profile::context::path_of(call, "automations");
    let wanted = crate::shared::schema::js_trim(name).to_lowercase();
    let changed = update(Path::new(&file), |rules| {
        let at = rules
            .iter()
            .position(|r| {
                r["name"]
                    .as_str()
                    .is_some_and(|n| n.to_lowercase() == wanted)
            })
            .ok_or_else(|| Failure::new("not_found", format!("no automation {name}")))?;
        Ok(match call.name.as_str() {
            "automations remove" => rules.remove(at),
            enable => {
                let on = enable == "automations enable";
                rules[at]["enabled"] = Value::Bool(on);
                rules[at].clone()
            }
        })
    })
    .map_err(|f| f.answer(json))?;
    let verb = match call.name.as_str() {
        "automations remove" => "Removed",
        "automations enable" => "Enabled",
        _ => "Disabled",
    };
    let shown = changed["name"].as_str().unwrap_or_default();
    Ok(say_data(json, &changed, &format!("{verb} {shown}")))
}

/// rules.ts `update`: `changeYaml` over the rules, checked again and written with the header.
fn update<T>(
    file: &Path,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, Failure>,
) -> Result<T, Failure> {
    crate::shared::yaml_list::update(file, &rules_schema(), HEADER, change)
}

/// `readYaml(file, AutomationRulesSchema)`, none when there is no file: the rules, or core's
/// error for a file that does not read or parse.
pub fn rules(file: &Path) -> Result<Vec<Value>, Failure> {
    crate::shared::yaml_list::read(file, &rules_schema())
}

/// As `rules`, for callers that take an `Option`.
pub fn read(file: &Path) -> Option<Result<Vec<Value>, Failure>> {
    Some(rules(file))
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

/// The events a `pr` rule can name.
pub const PR_EVENTS: &[&str] = &["opened", "check-failed", "review", "comment"];

/// AutomationRuleSchema.
pub(crate) fn rule_schema() -> S {
    let shape = obj(vec![
        ("name", trimmed(80)),
        ("project", trimmed(usize::MAX)),
        ("enabled", def(Bool, Value::Bool(true))),
        ("when", Enum(&["cron", "file", "state", "pr", "ticket"])),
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
        ("pr", opt(Enum(PR_EVENTS))),
        ("view", opt(trimmed(60))),
        ("run", Enum(&["skill", "send", "open", "refresh", "ask"])),
        ("bot", opt(trimmed(40))),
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
    let (trigger, needed): (&[&str], &[&str]) = TRIGGERS
        .iter()
        .find(|t| t.0 == when)
        .map_or((&[], &[]), |t| (t.1, t.2));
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
    for key in needed.iter().chain(required) {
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
    let fields: Vec<&str> = crate::shared::schema::js_trim(expression)
        .split(crate::shared::schema::is_js_space)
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
