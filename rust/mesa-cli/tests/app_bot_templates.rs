//! The app cases of bots made from a template (ADR-0039).

use crate::common;

use common::bots::{done, inside, refused, scout};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_templates_help() {
    case("bots-templates-help", &["bots", "templates", "--help"], 0);
}

const COVE: [&str; 2] = ["--project", "lantern-cove"];

/// lantern-cove on GitHub with a gh that is signed in.
fn on_github() -> Live {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    let remote = "https://github.com/acme/lantern-cove.git";
    live.git(&project, &["remote", "add", "origin", remote]);
    live.tool(
        "gh",
        "case \"$1\" in --version|auth) exit 0 ;; esac; exit 97\n",
    );
    live
}

fn template(listed: &Value, id: &str) -> Value {
    let all = listed["templates"].as_array().unwrap();
    all.iter().find(|t| t["id"] == id).unwrap().clone()
}

#[test]
fn the_list_says_what_a_project_is_missing() {
    let live = on_github();
    let listed = done(&live, &[&["templates"], &COVE[..]].concat());
    let all = listed["templates"].as_array().unwrap();
    let ids: Vec<&str> = all.iter().map(|t| t["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        [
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
            "finance"
        ]
    );
    // Each group is one run, as the app folds it.
    let mut groups: Vec<&str> = all.iter().map(|t| t["group"].as_str().unwrap()).collect();
    groups.dedup();
    assert_eq!(
        groups,
        ["Code", "Releases", "Planning", "Monitoring", "Personal"]
    );
    let review = &template(&listed, "pr-review")["rules"];
    assert_eq!(review.as_array().unwrap().len(), 1);
    assert_eq!(review[0]["name"], "review-asked");
    let ci = template(&listed, "ci-failures");
    assert_eq!(ci["available"], true);
    assert_eq!(
        ci["needs"],
        json!([{"need": "forge", "label": "GitHub", "ready": true}])
    );
    assert_eq!(
        ci["rules"],
        json!([
            {"name": "failed-check", "says": "When a check fails on a pull request in lantern-cove",
             "note": "Explains it in its chat", "when": "pr", "checkIn": false},
            {"name": "weekly", "says": "Mondays at 9:00 AM",
             "note": "Looks at its goals and writes to you, weekly", "when": "cron", "checkIn": true, "schedule":"0 9 * * 1"},
        ])
    );
    let triage = template(&listed, "ticket-triage");
    assert_eq!(triage["available"], false);
    assert_eq!(triage["needs"][0]["need"], "tracker");
    let fix = triage["needs"][0]["fix"].as_str().unwrap();
    assert!(fix.contains("mesa tickets follow"), "{fix}");

    // Signed out, the same project can have no CI bot, and the refusal names the fix.
    live.tool("gh", "case \"$1\" in --version) exit 0 ;; esac; exit 1\n");
    let ci = template(
        &done(&live, &[&["templates"], &COVE[..]].concat()),
        "ci-failures",
    );
    assert_eq!(ci["available"], false);
    let args = ["bots", "create", "ci", "--template", "ci-failures"];
    let (code, message) = refused(&live, &[&args[..], &COVE].concat(), &[]);
    assert_eq!(code, "usage");
    assert!(message.contains("gh auth login"), "{message}");
    let (_, message) = refused(&live, &args, &[]);
    assert!(message.contains("--project"), "{message}");
    let later = ["--enable", "failed-check", "--connect-later"];
    let (_, message) = refused(&live, &[&args[..], &later].concat(), &[]);
    assert!(message.contains("--project"), "{message}");
    assert_eq!(done(&live, &["list"]), json!([]));

    // Connected later, it is made at once, its rule on and waiting.
    let made = done(&live, &[&args[1..], &COVE, &later].concat());
    assert_eq!(made["rules"][0]["enabled"], true);
}

#[test]
fn a_bot_comes_with_its_goal_and_rules_that_are_off() {
    let live = on_github();
    let args = ["create", "ci", "--template", "ci-failures"];
    let args = [&args[..], &COVE].concat();
    let dry = done(&live, &[&args[..], &["--dry-run"]].concat());
    assert_eq!((&dry["made"], &dry["name"]), (&json!(false), &json!("ci")));
    assert_eq!(done(&live, &["list"]), json!([]));
    assert!(!live.home.join(".mesa/default/automations.yaml").exists());

    let made = done(&live, &args);
    assert_eq!(
        made["enable"],
        "mesa automations enable \"ci failed-check\" && mesa automations enable \"ci weekly\""
    );
    let shown = done(&live, &["show", "ci"]);
    assert_eq!(
        (&shown["avatar"], &shown["permissionMode"]),
        (&json!("owl-green"), &json!("trust"))
    );
    assert!(shown.get("setup").is_none(), "{shown}");
    // Another from it is another animal, as the list says before it is made.
    let listed = done(&live, &[&["templates"], &COVE[..]].concat());
    let next = template(&listed, "ci-failures")["avatar"].clone();
    assert!(!next.as_str().unwrap().starts_with("owl"), "{next}");
    let args = [
        &["create", "ci-two", "--template", "ci-failures"][..],
        &COVE,
    ]
    .concat();
    let second = done(&live, &args)["avatar"].clone();
    assert!(!second.as_str().unwrap().starts_with("owl"), "{second}");
    assert!(shown["purpose"].as_str().unwrap().contains("flake"));
    let goal = &shown["goals"][0];
    assert_eq!(goal["text"], "A red check always means something is broken");
    assert_eq!(goal["milestones"][0]["target"], "0");
    let rules = shown["rules"].as_array().unwrap();
    let rules: Vec<_> = rules.iter().map(|r| (&r["name"], &r["enabled"])).collect();
    let off = json!(false);
    assert_eq!(
        rules,
        [
            (&json!("ci failed-check"), &off),
            (&json!("ci weekly"), &off)
        ]
    );
    live.json(&["automations", "enable", "ci failed-check", "--json"], &[]);
}

/// The templates of 2027: none of their rules runs until the person turns it on, a monitor's neither.
#[test]
fn the_newer_templates_make_a_bot_whose_every_rule_is_off() {
    let live = on_github();
    // One that can only read, as some of them do.
    live.tool("claude", "echo '\"dontAsk\"'");
    let listed = done(&live, &[&["templates"], &COVE[..]].concat());
    let optional = |t: &&Value| t["rules"][0]["optional"] == true;
    let newer: Vec<&Value> = listed["templates"].as_array().unwrap().iter().collect();
    let newer: Vec<&Value> = newer.into_iter().filter(optional).collect();
    assert_eq!(newer.len(), 18);
    for template in newer {
        let id = template["id"].as_str().unwrap();
        let args = ["create", id, "--template", id, "--connect-later"];
        let made = match template["general"] == true {
            true => done(&live, &args),
            false => done(&live, &[&args[..], &COVE].concat()),
        };
        assert_eq!(made["permissionMode"], template["permissionMode"], "{id}");
        for rule in made["rules"].as_array().unwrap() {
            assert_eq!(rule["enabled"], false, "{id}");
            assert!(rule.get("optional").is_none(), "{rule}");
        }
    }
    let watcher = template(&listed, "release-watcher");
    assert_eq!(
        watcher["rules"][0]["says"],
        "When lantern-cove has a new release or tag, and again 2, 8 and 24 hours later"
    );
    let (code, text, _) = live.run(&["bots", "templates"], "", &[]);
    assert_eq!(code, Some(0));
    assert!(
        text.contains("own connectors: Calendar, Mail, Tasks"),
        "{text}"
    );
}

/// One that is too old for it would stop and wait for the person, so its template asks.
#[test]
fn a_template_that_only_reads_does_so_on_each_agent_that_can() {
    let live = on_github();
    let agy = |help: &str| {
        live.tool(
            "agy",
            &format!("case \"$1\" in --version) echo 1.6.7 ;; *) echo '{help}' ;; esac"),
        )
    };
    agy("auto, plan");
    let args = [
        "create",
        "day",
        "--template",
        "personal-assistant",
        "--agent",
    ];
    live.tool("claude", "echo '\"dontAsk\"'");
    let dry = |agent| done(&live, &[&args[..], &[agent, "--dry-run"]].concat());
    assert_eq!(dry("claude")["permissionMode"], "read");
    assert_eq!(dry("antigravity")["permissionMode"], "ask");
    let agents = live.json(&["agents", "--json"], &[])["data"].clone();
    let why = agents["antigravity"]["bots"]["read"]["why"].as_str();
    assert!(why.unwrap().contains("1.6.7"), "{agents}");
    agy("--gemini-dir");
    assert_eq!(dry("antigravity")["permissionMode"], "read");
    assert_eq!(dry("codex")["permissionMode"], "read");
}

#[test]
fn what_the_person_chose_goes_before_the_template() {
    let live = on_github();
    let args = [
        "create",
        "red",
        "--template",
        "ci-failures",
        "--goal",
        "No flake lives a week",
        "--avatar",
        "owl-red",
        "--enable",
        "failed-check",
    ];
    let made = done(&live, &[&args[..], &COVE].concat());
    assert_eq!(made["goals"][0]["text"], "No flake lives a week");
    assert_eq!(made["goals"][0]["milestones"][0]["target"], "0");
    assert_eq!(made["avatar"], "owl-red");
    assert_eq!(
        (&made["rules"][0]["enabled"], &made["rules"][1]["enabled"]),
        (&json!(true), &json!(false))
    );
    let wrong = [
        "bots",
        "create",
        "b",
        "--template",
        "ci-failures",
        "--enable",
        "tides",
    ];
    let (_, message) = refused(&live, &[&wrong[..], &COVE].concat(), &[]);
    assert!(message.contains("failed-check, weekly"), "{message}");
    let (_, message) = refused(&live, &["bots", "create", "b", "--dry-run"], &[]);
    assert!(message.contains("--template"), "{message}");
    // A bot makes none.
    live.session("home0001", json!({"bot": "red"}));
    let wrong = ["bots", "create", "b", "--template", "ci-failures"];
    let (code, _) = refused(&live, &[&wrong[..], &COVE].concat(), &inside("home0001"));
    assert_eq!(code, "usage");
}

#[test]
fn an_advisor_runs_on_a_model_its_authors_do_not() {
    let live = on_github();
    let args = ["create", "advisor", "--template", "advisor"];
    let made = done(&live, &[&args[..], &COVE].concat());
    assert_eq!(
        (&made["agent"], &made["model"], &made["advisorMode"]),
        (&json!("claude"), &json!("opus"), &json!("questions"))
    );
}

const MINE: &str = "id: tides
group: Mine
name: Tide watch
pitch: Reads the tide tables.
purpose: Watch the tide tables.
does: [Reads them]
goals: [{text: Keep the tables right}]
rules: [{name: morning, note: Reads them, when: cron, cron: 0 9 * * *, prompt: Read the tides}]
";

#[test]
fn a_template_of_ones_own_is_listed_and_a_broken_one_named() {
    let live = Live::new();
    scout(&live);
    live.write(".mesa/default/templates/bots/tides.yaml", MINE);
    let broken = MINE
        .replace("cron: 0 9 * * *", "cron: noon")
        .replace("id: tides", "id: noon");
    live.write(".mesa/default/templates/bots/noon.yaml", &broken);
    let listed = done(&live, &["templates"]);
    let mine = template(&listed, "tides");
    assert_eq!(
        (&mine["source"], &mine["available"]),
        (&json!("profile"), &json!(true))
    );
    assert_eq!(listed["templates"].as_array().unwrap().last(), Some(&mine));
    let broken = listed["broken"].as_array().unwrap();
    assert_eq!((broken.len(), &broken[0]["file"]), (1, &json!("noon.yaml")));
    assert!(broken[0]["why"].as_str().unwrap().contains("cron"));
    let made = done(&live, &["create", "--template", "tides"]);
    assert_eq!(
        (&made["name"], &made["rules"][0]["name"]),
        (&json!("tides"), &json!("tides morning"))
    );
    let (code, message) = refused(&live, &["bots", "create", "b", "--template", "noon"], &[]);
    assert_eq!(code, "not_found");
    assert!(message.contains("noon.yaml"), "{message}");
}
