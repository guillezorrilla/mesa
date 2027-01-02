//! The templates there are: those Mesa ships, from `rust/mesa-core/templates/bots/`, then the
//! person's own in the profile's `templates/bots/`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::agents::permission_modes::{BOT_MODE_NAMES, DEFAULT_BOT_MODE};
use crate::automations::rules;
use crate::bots::goals::proactive;
use crate::bots::{bot_file, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::*;

macro_rules! shipped {
    ($($id:literal),* $(,)?) => {
        &[$(($id, include_str!(concat!("../../../templates/bots/", $id, ".yaml")))),*]
    };
}

/// The shipped ones, each by its id, in the order the app lists them.
const SHIPPED: &[(&str, &str)] = shipped![
    "pr-review",
    "bug-investigation",
    "advisor",
    "acceptance-tester",
    "agent-work",
    "dependency-updates",
    "security-check",
    "ci-failures",
    "release-readiness",
    "release-assistant",
    "release-watcher",
    "ticket-triage",
    "backlog-cleanup",
    "feedback-digest",
    "spec-drafts",
    "docs-upkeep",
    "chief-of-staff",
    "daily-standup",
    "work-coach",
    "e2e-guardian",
    "ci-guardian",
    "incident-triage",
    "infrastructure-watch",
    "replies-owed",
    "personal-assistant",
    "research",
    "content",
    "hiring",
    "finance",
];
/// What a template can need before its bot can work.
const NEEDS: &[&str] = &["forge", "tracker", "slack"];

fn schema() -> S {
    let line = || filled(200);
    let long = || filled(20_000);
    let milestone = obj(vec![
        ("text", line()),
        ("measure", line()),
        ("target", opt(line())),
    ]);
    let goal = obj(vec![
        ("text", line()),
        (
            "milestones",
            def(Items(Box::new(milestone), 0, 5), json!([])),
        ),
    ]);
    let mut rule = vec![("name", Pattern(store::is_name, "a rule's name is a slug"))];
    rule.push(("note", line()));
    rule.push(("prompt", long()));
    // Off in New bot and with no `--enable` too, where other rules that are its work start on.
    rule.push(("optional", opt(Bool)));
    rule.push(("monitor", opt(crate::automations::monitor::schema())));
    rule.push(("when", line()));
    // Each trigger's own keys, checked as the rule's when it is made one.
    let triggers = rules::TRIGGERS.iter().flat_map(|trigger| trigger.1);
    rule.extend(triggers.map(|key| (*key, opt(line()))));
    obj(vec![
        ("id", Pattern(store::is_name, "a template's id is a slug")),
        ("group", line()),
        ("name", line()),
        ("pitch", line()),
        ("purpose", long()),
        ("does", Items(Box::new(line()), 1, 3)),
        ("goals", Items(Box::new(goal), 1, 5)),
        ("rules", def(list(obj(rule)), json!([]))),
        ("checkIns", def(record(line()), json!({}))),
        (
            "permissionMode",
            def(Enum(BOT_MODE_NAMES), json!(DEFAULT_BOT_MODE)),
        ),
        ("needs", def(list(Enum(NEEDS)), json!([]))),
        // It works on no one project, so its chat starts in General.
        ("general", opt(Bool)),
        // What it reads with the agent's own connectors, which Mesa cannot check.
        ("connectors", opt(list(line()))),
        ("skills", def(list(line()), json!([]))),
        ("avatar", opt(line())),
        // Asks in New bot whether it may see how the other bots stand; it never says yes itself.
        ("overview", opt(Only(true.into()))),
        ("advisorMode", opt(Enum(crate::bots::advisor::mode::MODES))),
        ("advisorLines", opt(PosInt)),
    ])
}

/// The template `text` of `file` holds, once a bot can be made from it.
fn read(file: &Path, text: &str) -> Result<Value, Failure> {
    checked(file, &crate::shared::formats::yaml::read(file, text)?)
}

/// The template `given`, of `file`, once a bot can be made from it.
pub(crate) fn checked(file: &Path, given: &Value) -> Result<Value, Failure> {
    let name = file.display().to_string();
    let template = crate::shared::formats::yaml_list::parsed(&schema(), given, &name)?;
    let template = bot_file::texts(&template, &crate::shared::text::untrusted::typeable);
    let wrong = |why: String| Failure::new("invalid_config", format!("{name}: {why}"));
    bot_file::goals(&template)?;
    if let [unknown, ..] = bot_file::checkins(&template).1[..] {
        return Err(wrong(format!("there is no check-in {unknown}")));
    }
    for rule in rules_of(&template, &json!({"name": "bot", "project": "project"})) {
        check(&rules::rule_schema(), Some(&rule))
            .map_err(|issues| invalid_config(&format!("{name}: {}", rule["name"]), &issues))?;
    }
    if let Some(avatar) = template["avatar"].as_str() {
        crate::bots::record::avatar::checked(&Value::Null, avatar).map_err(|f| wrong(f.message))?;
    }
    Ok(template)
}

/// The rules and check-ins of `template` as `bot` gets them, each named after the bot and off.
pub(crate) fn rules_of(template: &Value, bot: &Value) -> Vec<Value> {
    let name = bot["name"].as_str().unwrap_or_default();
    let own = template["rules"].as_array().into_iter().flatten();
    let own = own.map(|given| {
        let mut rule = bot_file::rule(bot, given);
        if template.get("advisorLines").is_some()
            && rule["when"] == "pr"
            && rule["pr"] == "checks-passed"
        {
            rule["project"] = json!(crate::bots::advisor::advises::PROJECTS);
        }
        // Keep the original short name for --enable, even when the selected tools change.
        let suffix = if template["source"] == "shipped" && given["monitor"]["sources"].is_array() {
            "monitor"
        } else {
            given["name"].as_str().unwrap_or_default()
        };
        rule["name"] = json!(rules::preset_name(name, suffix));
        rule
    });
    let (checkins, _) = bot_file::checkins(template);
    let checkins = checkins
        .into_iter()
        .map(|(preset, cron)| proactive::rule(bot, preset, cron));
    let all = own.chain(checkins).map(|mut rule| {
        rule["enabled"] = json!(false);
        rule
    });
    all.collect()
}

/// The names `template` calls its rules and check-ins by, in the order of `rules_of`.
pub(crate) fn rule_names(template: &Value) -> Vec<&str> {
    let own = template["rules"].as_array().into_iter().flatten();
    let own = own.filter_map(|rule| rule["name"].as_str());
    let (checkins, _) = bot_file::checkins(template);
    own.chain(checkins.into_iter().map(|(preset, _)| preset))
        .collect()
}

pub(crate) fn folder(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("templates/bots")
}

/// Every template, the shipped ones first, each with its `source`; and each file of the person's
/// that is none, with why.
pub(crate) fn all(call: &Call) -> Result<(Vec<Value>, Vec<Value>), Failure> {
    let mut all = Vec::new();
    for (id, text) in SHIPPED {
        let mut template = read(Path::new(&format!("{id}.yaml")), text)?;
        template["source"] = json!("shipped");
        all.push(template);
    }
    let mut broken = Vec::new();
    let files = std::fs::read_dir(folder(call)).into_iter().flatten();
    let mut files: Vec<PathBuf> = files.flatten().map(|entry| entry.path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "yaml" || e == "yml"));
    files.sort();
    for file in files {
        let found = crate::shared::state::read_text(&file)
            .and_then(|text| read(&file, &text))
            .and_then(
                |template| match all.iter().any(|t| t["id"] == template["id"]) {
                    true => {
                        let message = format!("there is a template {} already", template["id"]);
                        Err(Failure::new("invalid_config", message))
                    }
                    false => Ok(template),
                },
            );
        match found {
            Ok(mut template) => {
                template["source"] = json!("profile");
                all.push(template);
            }
            Err(failure) => {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                broken.push(json!({"file": name, "why": failure.message}));
            }
        }
    }
    Ok((all, broken))
}

/// The template `id`.
pub(crate) fn get(call: &Call, id: &str) -> Result<Value, Failure> {
    let (all, broken) = all(call)?;
    let found = all.into_iter().find(|t| t["id"] == id);
    found.ok_or_else(|| {
        let mut message = format!("no template {id}; see mesa bots templates");
        for file in &broken {
            let text = |key: &str| file[key].as_str().unwrap_or_default();
            message.push_str(&format!("; {} was skipped: {}", text("file"), text("why")));
        }
        Failure::new("not_found", message)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::goals;

    #[test]
    fn every_shipped_template_is_a_bot_with_one_goal_and_rules_that_are_off() {
        for (id, text) in SHIPPED {
            let template = read(Path::new(id), text).unwrap_or_else(|f| panic!("{}", f.message));
            assert_eq!(template["id"], *id);
            assert_eq!(template["does"].as_array().unwrap().len(), 3, "{id}");
            let goals = bot_file::goals(&template).unwrap();
            assert_eq!(goals.len(), 1, "{id}");
            assert_eq!(goals::milestones(&goals[0]).len(), 1, "{id}");
            let rules = rules_of(&template, &json!({"name": "ci", "project": "lantern-cove"}));
            assert_eq!(rules.len(), rule_names(&template).len());
            assert_eq!(rules.is_empty(), *id == "advisor", "{id}");
            for rule in &rules {
                assert_eq!(
                    (&rule["enabled"], &rule["bot"]),
                    (&json!(false), &json!("ci"))
                );
            }
        }
    }

    #[test]
    fn a_file_that_makes_no_bot_says_why() {
        let (_, good) = SHIPPED[0];
        for (from, to, why) in [
            ("id: pr-review", "id: PR review", "slug"),
            ("pr: review-asked", "pr: closed", "pr"),
            (
                "group: Code",
                "group: Code\ncheckIns:\n  yearly: 0 9 * * 1",
                "check-in yearly",
            ),
            ("needs: [forge]", "needs: [fax]", "needs"),
            ("avatar: fox-purple", "avatar: newt-plum", "newt-plum"),
            ("group: Code", "colour: Code", "group"),
        ] {
            let refused = read(Path::new("mine.yaml"), &good.replace(from, to)).unwrap_err();
            assert!(refused.message.contains(why), "{to}: {}", refused.message);
            assert!(refused.message.contains("mine.yaml"), "{}", refused.message);
        }
    }
}
