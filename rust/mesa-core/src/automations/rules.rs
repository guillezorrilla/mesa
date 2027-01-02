//! The profile's automation rules file (automations/rules.ts `automationRules`): read as
//! AutomationRulesSchema reads it (`read`), and `mesa automations add`: one rule checked as
//! AutomationRuleSchema checks it (automations/schema.ts), its project found, then appended under
//! the file's lock, written as writeYaml writes it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;

use crate::automations::triggers::limits::{self, LIMITS};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::record::store::GENERAL_PROJECT;
use crate::shared::formats::schema::*;
use crate::shared::formats::yaml_list::parsed;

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
pub(crate) const TRIGGERS: &[(&str, &[&str], &[&str])] = &[
    ("cron", &["cron"], &["cron"]),
    ("file", &["file"], &["file"]),
    ("state", &["state"], &["state"]),
    ("pr", &["pr", "again", "author", "label", "into"], &["pr"]),
    ("ticket", &["view", "savedView", "changes"], &[]),
    // A bot asked on a ticket or a pull request (bots/asks), never in this file.
    ("asked", &[], &[]),
    // What a bot waits for once (bots/waits), never in this file either.
    ("once", &[], &[]),
];
const ACTIONS: &[(&str, &[&str], &[&str])] = &[
    ("skill", &["skill", "args", "agent"], &["skill"]),
    ("send", &["session", "prompt"], &["session", "prompt"]),
    ("open", &["goal", "agent"], &["goal"]),
    ("refresh", &["notes", "agent"], &[]),
    ("ask", &["bot", "prompt", "preset", "monitor"], &["bot"]),
];
/// A bot's Heartbeat and check-ins, whose prompt is built from its goals when one is due
/// (bots/goals/prompts.rs).
pub const PRESETS: &[&str] = &["heartbeat", "daily", "weekly", "monthly"];

/// `mesa automations add`: the CLI's parseDocument, then rules.ts `add`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(add(call).unwrap_or_else(|code| code))
}

/// `mesa automations edit`: the rule `name` replaced whole by another definition, in its place.
pub fn edit(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::config::opened(call)?;
    let name = call.arg("name");
    let file = crate::profile::context::path_of(call, "automations");
    let was = rules(Path::new(&file))?;
    let was = position(&was, name)
        .map(|at| was[at].clone())
        .ok_or_else(|| Failure::new("not_found", format!("no automation {name}")))?;
    if was.get("preset").is_some() {
        let message = "mesa bots heartbeat and mesa bots checkins change a bot's presets";
        return Err(Failure::new("usage", message));
    }
    let rule = checked(call, definition(call.arg("definition"))?)?;
    replaced(call, &was, &rule)?;
    turned_on(call, &was, &rule)?;
    let text = format!("Changed {}", rule["name"].as_str().unwrap_or_default());
    Ok(say_data(
        call.json,
        &rule,
        &with_scheduler(call, &rule, text),
    ))
}

fn add(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let rule = definition(call.arg("definition"))
        .and_then(|input| checked(call, input))
        .and_then(|rule| replaced(call, &Value::Null, &rule).map(|()| rule))
        .map_err(|f| f.answer(json))?;
    let name = rule["name"].as_str().unwrap_or_default();
    let text = format!("Added {name}");
    Ok(say_data(json, &rule, &with_scheduler(call, &rule, text)))
}

/// `text`, and that nothing runs `rule` while it is on and the scheduler is not installed.
fn with_scheduler(call: &Call, rule: &Value, text: String) -> String {
    let on = rule["enabled"] == true;
    let missing = on.then(|| crate::automations::scheduler::missing(call, true));
    match missing.flatten() {
        Some(missing) => format!("{text}\n{missing}"),
        None => text,
    }
}

/// The rule a person or a bot wrote as `text`, not checked yet.
pub(crate) fn definition(text: &str) -> Result<Value, Failure> {
    let usage = |message: &str| Failure::new("usage", message);
    let mut input = crate::shared::formats::yaml::caught(text)
        .map_err(|_| usage("automation definition is not valid YAML"))?;
    // A definition copied from automations list never sets its own counters.
    if input.get("monitor").is_some()
        && let Some(fields) = input.as_object_mut()
    {
        fields.shift_remove("monitorStats");
    }
    if input.get("preset").is_some() {
        let message = "mesa bots heartbeat and mesa bots checkins make a bot's presets";
        return Err(usage(message));
    }
    Ok(input)
}

/// `input` as the rule it is, once its bot, its project and its view are there.
pub(crate) fn checked(call: &Call, mut input: Value) -> Result<Value, Failure> {
    if input["run"] == "ask" {
        for_bot(call, &mut input)?;
    }
    valid(call, &input)
}

/// `input` as the rule it is, once its project and its view are there; its bot is the caller's to
/// know.
pub(crate) fn valid(call: &Call, input: &Value) -> Result<Value, Failure> {
    let rule = parsed(&rule_schema(), input, "automation")?;
    if rule["when"] == "asked" {
        let message = "a bot takes asks with no rule: mesa bots set <name> asks on";
        return Err(Failure::new("usage", message));
    }
    if rule["when"] == "once" {
        let message = "a bot waits for something once with no rule: mesa bots waits add";
        return Err(Failure::new("usage", message));
    }
    crate::profile::config::opened(call)?;
    let project = rule["project"].as_str().unwrap_or_default();
    // A bot of no project runs in General, whose sessions and clock a rule can watch too.
    let general = project == GENERAL_PROJECT
        && rule["run"] == "ask"
        && (rule["when"] == "cron" || rule["when"] == "state" || rule.get("savedView").is_some());
    if !general && !crate::bots::advisor::advises::review_rule(&rule) {
        crate::projects::registry::registered_failure(call, project)?;
    }
    if let Some(view) = rule["savedView"].as_str() {
        let tickets = crate::tickets::views::loaded(call)?;
        if crate::tickets::views::view_at(&tickets, view).is_none() {
            return Err(Failure::usage(format!(
                "No saved view named {view}. Choose one in Tasks."
            )));
        }
    }
    if let Some(view) = rule["view"].as_str() {
        followed_view(call, project, view)?;
    }
    limits::checked(call, &rule, project)?;
    Ok(rule)
}

/// Where the rule `name` is in `rules`, case and outer spaces aside.
pub(crate) fn position(rules: &[Value], name: &str) -> Option<usize> {
    let wanted = js_trim(name).to_lowercase();
    rules.iter().position(|r| {
        r["name"]
            .as_str()
            .is_some_and(|n| n.to_lowercase() == wanted)
    })
}

/// The checked rule `rule` in the place of the rule `was`: null for `was` adds it, and null for
/// `rule` takes `was` away.
pub(crate) fn replaced(call: &Call, was: &Value, rule: &Value) -> Result<(), Failure> {
    let file = crate::profile::context::path_of(call, "automations");
    update(Path::new(&file), |rules| {
        let at = was["name"].as_str().and_then(|name| position(rules, name));
        let name = rule["name"].as_str().unwrap_or_default();
        if position(rules, name).is_some_and(|other| Some(other) != at) {
            let message = format!("automation {name} already exists");
            return Err(Failure::new("usage", message));
        }
        match (at, rule.is_null()) {
            (Some(at), true) => drop(rules.remove(at)),
            (Some(at), false) => rules[at] = rule.clone(),
            (None, true) => {}
            (None, false) => rules.push(rule.clone()),
        }
        Ok(())
    })
}

/// Checks that can write to a provider need approval unless the person explicitly opts in.
pub(crate) fn bot_guardrail(rule: &Value) -> &'static str {
    match rule["monitor"]["response"].as_str() {
        Some("ticket" | "pr") => "ask",
        _ => "allow",
    }
}

/// Use the bot's spelling, project and default permission for a new rule.
fn for_bot(call: &Call, rule: &mut Value) -> Result<(), Failure> {
    let Some(name) = rule["bot"].as_str().map(str::to_owned) else {
        return Ok(());
    };
    let bot = crate::bots::store::get(call, &name)?;
    if crate::bots::advisor::advises::review_rule(rule) && bot.get("advisorLines").is_none() {
        return Err(Failure::usage(
            "Only an Advisor can review its advised projects",
        ));
    }
    rule["bot"] = bot["name"].clone();
    if rule.get("project").is_none() {
        rule["project"] = bot["project"].as_str().unwrap_or(GENERAL_PROJECT).into();
    }
    if rule.get("guardrail").is_none() {
        rule["guardrail"] = bot_guardrail(rule).into();
    }
    crate::bots::projects::keep_rule(&bot, rule)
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

/// The name of the rule that is the `preset` of the bot `name`.
pub(crate) fn preset_name(name: &str, preset: &str) -> String {
    format!("{name} {preset}")
}

/// The rules of the bot `was` follow it to the name in its record `bot`, and so do their waiting
/// runs; its presets and waits follow it to its project too.
/// shortcut: a pull request or ticket that arrives between the last tick and the rename is taken
/// as seen; carry the observations over if a rename ever loses one.
pub(crate) fn follow_bot(call: &Call, was: &str, bot: &Value) -> Result<(), Failure> {
    let follow = |rule: &mut Value| {
        rule["bot"] = bot["name"].clone();
        if let Some(preset) = rule["preset"].as_str() {
            let name = bot["name"].as_str().unwrap_or_default();
            rule["name"] = preset_name(name, preset).into();
        }
        if rule.get("preset").is_some() || rule["when"] == "once" {
            rule["project"] = bot["project"].as_str().unwrap_or(GENERAL_PROJECT).into();
        }
        if rule["when"] == "asked" {
            let mut asks = crate::bots::asks::settings::rules(bot);
            let same = asks.iter().position(|a| a["project"] == rule["project"]);
            if !asks.is_empty() {
                *rule = asks.swap_remove(same.unwrap_or(0));
            }
        }
    };
    change_of_bot(call, was, follow)?;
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
                follow(&mut run["rule"]);
            }
        }
    })
    .ok_or_else(|| crate::automations::scheduler::refusal(file))
}

/// The projects the `enabled` rules on one of the triggers `when` name, each once, in their order.
pub fn projects_of(enabled: &[&Value], when: &[&str]) -> Vec<String> {
    let mut projects = Vec::new();
    for rule in enabled
        .iter()
        .filter(|r| when.iter().any(|w| r["when"] == *w))
    {
        if let Some(p) = super::triggers::project_read::scope(rule)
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

/// A rule on a merge, a release or a conflict that was off looks first again: what came meanwhile is no news.
fn turned_on(call: &Call, was: &Value, rule: &Value) -> Result<(), Failure> {
    let again = rule["pr"] == "conflicted" || LANDED.iter().any(|event| rule["pr"] == *event);
    let file = crate::profile::context::path_of(call, "automationState");
    let file = Path::new(&file);
    if !again || was["enabled"] == true || rule["enabled"] != true || !file.exists() {
        return Ok(());
    }
    let key = crate::automations::tick::observation_key(rule);
    crate::automations::scheduler::update(file, |ledger| {
        if let Some(observations) = ledger["observations"].as_object_mut() {
            crate::automations::triggers::pr::forget(observations, &key);
        }
    })
}

/// The complete normalized definition, including the current switch position.
pub(crate) fn revision(rule: &Value) -> String {
    crate::shared::hash::sha256(rule.to_string().as_bytes())
}

/// `automations remove`, `enable` and `disable` (rules.ts `remove`, `setEnabled`): the rule
/// named, case and outer spaces aside, taken out or switched under the file's lock.
pub fn change(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    crate::profile::config::loaded(call)?;
    let name = call.arg("name");
    let file = crate::profile::context::path_of(call, "automations");
    let bots = crate::bots::store::list(call).map_err(|f| f.answer(json))?;
    let mut was = Value::Null;
    let changed = update(Path::new(&file), |rules| {
        let at = position(rules, name)
            .ok_or_else(|| Failure::new("not_found", format!("no automation {name}")))?;
        was = rules[at].clone();
        Ok(match call.name.as_str() {
            "automations remove" => rules.remove(at),
            enable => {
                if let Some(expected) = call.values.value("revision")
                    && revision(&rules[at]) != expected
                {
                    return Err(Failure::usage("The rule changed. Refresh and try again."));
                }
                let on = enable == "automations enable";
                let bot = bots.iter().find(|b| b["name"] == rules[at]["bot"]);
                if on && let Some(bot) = bot {
                    crate::bots::projects::keep_rule(bot, &rules[at])?;
                }
                if on
                    && rules[at].get("preset").is_some()
                    && let Some(bot) = bot
                {
                    crate::bots::goals::needed(bot)?;
                }
                rules[at]["enabled"] = Value::Bool(on);
                rules[at].clone()
            }
        })
    })
    .map_err(|f| f.answer(json))?;
    turned_on(call, &was, &changed).map_err(|f| f.answer(json))?;
    let verb = match call.name.as_str() {
        "automations remove" => "Removed",
        "automations enable" => "Enabled",
        _ => "Disabled",
    };
    let shown = changed["name"].as_str().unwrap_or_default();
    let text = format!("{verb} {shown}");
    let text = match call.name.as_str() {
        "automations enable" => with_scheduler(call, &changed, text),
        _ => text,
    };
    Ok(say_data(json, &changed, &text))
}

/// rules.ts `update`: `changeYaml` over the rules, checked again and written with the header.
pub(crate) fn update<T>(
    file: &Path,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, Failure>,
) -> Result<T, Failure> {
    crate::shared::formats::yaml_list::update(file, &rules_schema(), HEADER, change)
}

/// `readYaml(file, AutomationRulesSchema)`, none when there is no file: the rules, or core's
/// error for a file that does not read or parse.
pub fn rules(file: &Path) -> Result<Vec<Value>, Failure> {
    crate::shared::formats::yaml_list::read(file, &rules_schema())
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
pub const PR_EVENTS: &[&str] = &[
    "opened",
    "check-failed",
    "checks-passed",
    "review-asked",
    "review",
    "comment",
    "conflicted",
    "merged",
    "released",
];
/// Those of them a rule can look at `again`, hours after: what they started shows only with time.
const LANDED: &[&str] = &["merged", "released"];

/// The hours after its event at which `rule` looks again, as `2,8,24`, the soonest first.
pub(crate) fn again_hours(rule: &Value) -> Vec<i64> {
    let hours = rule["again"].as_str().unwrap_or_default().split(',');
    hours.filter_map(|hour| hour.parse().ok()).collect()
}

fn hours(text: &str) -> bool {
    let all: Option<Vec<i64>> = text.split(',').map(|hour| hour.parse().ok()).collect();
    all.is_some_and(|all| {
        all.len() <= 6
            && all.iter().all(|hour| (1..=72).contains(hour))
            && all.windows(2).all(|two| two[0] < two[1])
    })
}

/// AutomationRuleSchema.
pub(crate) fn rule_schema() -> S {
    let shape = obj(vec![
        ("name", trimmed(80)),
        ("project", trimmed(usize::MAX)),
        ("enabled", def(Bool, Value::Bool(true))),
        (
            "when",
            Enum(&["cron", "file", "state", "pr", "ticket", "asked", "once"]),
        ),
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
        (
            "again",
            opt(Pattern(
                hours,
                "again takes up to six hours after the event, 1 to 72, the soonest first: 2,8,24",
            )),
        ),
        ("author", opt(trimmed(255))),
        ("label", opt(trimmed(255))),
        ("into", opt(trimmed(255))),
        ("view", opt(trimmed(60))),
        ("savedView", opt(trimmed(60))),
        ("changes", opt(trimmed(200))),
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
        ("monitor", opt(super::monitor::schema())),
        ("preset", opt(Enum(PRESETS))),
        ("goal", opt(long())),
        ("notes", opt(Bool)),
        ("agent", opt(Enum(crate::profile::config::AGENTS))),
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
    if rule.get("again").is_some() && !LANDED.iter().any(|event| rule["pr"] == *event) {
        issues.push(("again", "again goes with pr: merged or released".into()));
    }
    for key in LIMITS {
        if rule["pr"] == "released" && rule.get(key).is_some() {
            let message = format!("{key} goes with a pull request, which a release or tag is not");
            issues.push((key, message));
        }
    }
    if rule.get("savedView").is_some() && rule.get("view").is_some() {
        issues.push((
            "savedView",
            "choose either a saved view or a followed view".into(),
        ));
    }
    if run != "ask" && (rule.get("savedView").is_some() || rule.get("changes").is_some()) {
        issues.push(("run", "saved views and change checks are for bots".into()));
    }
    if run == "ask" && rule.get("prompt").is_some() == rule.get("preset").is_some() {
        issues.push(("prompt", "prompt is required".to_owned()));
    }
    if rule.get("monitor").is_some()
        && (!matches!(when, "file" | "cron")
            || rule["prompt"].as_str().is_none_or(|s| s.trim().is_empty()))
    {
        issues.push((
            "monitor",
            "A monitor needs a schedule or event file and something to watch".into(),
        ));
    }
    if super::monitor::sources(&rule["monitor"]).iter().any(|row| {
        row["check"] == "status" && (when != "cron" || !super::monitor::valid_status(row))
    }) {
        issues.push(("monitor", "Status checks require a supported scheduled source and an explicit scope without a Slack channel".into()));
    }
    if when != "file"
        && super::monitor::sources(&rule["monitor"])
            .iter()
            .any(|row| row["source"] == "Webhook")
    {
        issues.push(("monitor", "A webhook needs a local relay file".into()));
    }
    if rule["monitor"]["response"] == "pr" && rule["project"] == GENERAL_PROJECT {
        issues.push(("project", "Choose a project for a draft PR".into()));
    }
    for key in ["cron", "changes"] {
        if let Some(cron) = rule[key].as_str().filter(|c| !c.is_empty())
            && crate::automations::cron::fields(cron).is_none()
        {
            issues.push((key, "invalid five-field numeric cron".to_owned()));
        }
    }
    issues
}
