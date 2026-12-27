//! The app cases of a bot's rules (ADR-0039): asked in its Home by the automations tick.

use crate::common;

use common::bots::{
    LEDGER, chat, hook, inside, later, once, refused, runs, scheduled, scout, set, tick,
    with_claude,
};
use common::{Live, case};
use serde_json::{Value, json};

const RULE: &str =
    "{name: tides, when: cron, cron: '* * * * *', run: ask, bot: Scout, prompt: 'Read the tides'}";

fn add(live: &Live, rule: &str) -> Value {
    live.json(&["automations", "add", rule, "--json"], &[])["data"].clone()
}

fn live_event(live: &Live, id: &str) {
    live.write("code/lantern-cove/build.id", id);
    tick(live);
    let history = runs(live);
    if let Some(run) = history
        .as_array()
        .unwrap()
        .iter()
        .find(|run| run["status"] == "pending")
    {
        live.json(
            &[
                "automations",
                "cancel",
                run["id"].as_str().unwrap(),
                "--json",
            ],
            &[],
        );
    }
}

#[test]
fn monitoring_starters_and_a_scheduled_check_through_the_bots_agent() {
    let live = with_claude();
    let templates = live.json(&["bots", "templates", "--json"], &[]);
    let group: Vec<_> = templates["data"]["templates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["group"] == "Monitoring")
        .collect();
    assert_eq!(group.len(), 4);
    for (template, (id, source, cron)) in group.iter().zip([
        ("e2e-guardian", "Bitrise", "0 6 * * 1-5"),
        ("ci-guardian", "Jenkins", "*/15 * * * *"),
        ("incident-triage", "Sentry", "*/15 * * * *"),
        ("infrastructure-watch", "GCP", "*/15 * * * *"),
    ]) {
        assert_eq!(template["id"], id);
        assert!(template["rules"][0].get("optional").is_none());
        let dry = live.json(
            &[
                "bots",
                "create",
                "watch",
                "--template",
                id,
                "--project",
                "lantern-cove",
                "--dry-run",
                "--json",
            ],
            &[],
        );
        let rule = &dry["data"]["rules"][0];
        assert_eq!(rule["enabled"], true, "{dry}");
        assert_eq!(rule["cron"], cron);
        assert_eq!(
            rule["monitor"],
            json!({"source":source,"response":"investigate"})
        );
        assert_eq!(dry["data"]["permissionMode"], "trust");
    }
    let sources = json!([{"source":"Datadog","scope":"production"}, {"source":"Night Watch","server":"night-watch"}, {"source":"Slack","channel":"#ops"}]);
    let selection = sources.to_string();
    let dry = live.json(
        &[
            "bots",
            "create",
            "watch",
            "--template",
            "incident-triage",
            "--sources",
            &selection,
            "--dry-run",
            "--json",
        ],
        &[],
    );
    let chosen = &dry["data"]["rules"][0];
    assert_eq!(chosen["monitor"]["sources"], sources, "{dry}");
    assert_eq!(chosen["enabled"], true);
    assert_eq!(chosen["cron"], "*/15 * * * *");
    assert!(!dry["data"].to_string().contains("Sentry"), "{dry}");
    for bad in [
        "[]",
        r#"[{"source":"https://example.com"}]"#,
        r#"[{"source":"Slack","channel":"bad value"}]"#,
        r#"[{"source":"Webhook"}]"#,
        r#"[{"source":"webhook"}]"#,
    ] {
        refused(
            &live,
            &[
                "bots",
                "create",
                "watch",
                "--template",
                "incident-triage",
                "--sources",
                bad,
                "--dry-run",
            ],
            &[],
        );
    }
    let off = live.json(
        &[
            "bots",
            "create",
            "watch",
            "--template",
            "infrastructure-watch",
            "--enable=",
            "--watch",
            "orders",
            "--channel",
            "#ops",
            "--dry-run",
            "--json",
        ],
        &[],
    );
    let off = &off["data"]["rules"][0];
    assert_eq!(off["enabled"], false, "{off}");
    assert_eq!(off["monitor"]["channel"], "#ops");
    assert!(off["prompt"].as_str().unwrap().contains("orders"));
    live.write(".mesa/default/templates/bots/watch-job.yaml", r#"id: watch-job
group: Mine
name: Watch job
pitch: Watch builds.
purpose: Diagnose failed builds.
does: [Checks builds]
goals: [{text: Fix failures}]
rules: [{name: ci, note: Check builds, when: cron, cron: '0 9 * * *', prompt: Check builds, monitor: {source: Jenkins, response: pr, channel: dev}}]
"#);
    let direct = live.json(
        &[
            "bots",
            "create",
            "watch",
            "--template",
            "watch-job",
            "--project",
            "lantern-cove",
            "--channel=",
            "--dry-run",
            "--json",
        ],
        &[],
    );
    let direct = &direct["data"]["rules"][0];
    assert_eq!(direct["guardrail"], "ask", "{direct}");
    assert!(direct["monitor"].get("channel").is_none());
    let relay = Live::new();
    scout(&relay);
    scheduled(&relay);
    add(
        &relay,
        "{name: relay, bot: scout, run: ask, when: file, file: build.id, prompt: Check deploys, monitor: {source: Webhook, response: report}, guardrail: ask}",
    );
    tick(&relay);
    for id in ["build-a", "build-a", "build-b", "build-a"] {
        live_event(&relay, id);
    }
    let history = runs(&relay);
    assert_eq!(history.as_array().unwrap().len(), 2, "{history}");
    assert!(!history.to_string().contains("build-a"));
    let ticket = "{name: ticket, bot: scout, run: ask, when: cron, cron: '0 9 * * *', prompt: Check failures, monitor: {source: Jenkins, response: ticket}}";
    assert_eq!(add(&relay, ticket)["guardrail"], "ask");
    let allowed = ticket.replace("name: ticket", "name: allowed, guardrail: allow");
    assert_eq!(add(&relay, &allowed)["guardrail"], "allow");
    scheduled(&live);
    let rule = RULE.replace("prompt: 'Read the tides'", "prompt: 'Check the tide job', monitor: {sources: [{source: Jenkins, server: plugin:jenkins:jenkins}, {source: Night Watch, scope: production}, {source: Slack, channel: '#ops'}], response: investigate}");
    for bad in [
        rule.replace("plugin:jenkins:jenkins", "https://user@server"),
        rule.replace("investigate", "deploy"),
        rule.replace("when: cron, cron: '* * * * *'", "when: state, state: idle"),
    ] {
        assert_eq!(
            refused(&live, &["automations", "add", &bad], &[]).0,
            "invalid_config"
        );
    }
    assert_eq!(
        add(&live, &rule)["monitor"]["sources"][0]["server"],
        "plugin:jenkins:jenkins"
    );
    let run = tick(&live)[0].clone();
    assert_eq!(run["status"], "done", "{run}");
    let typed = format!("typed-{}", run["result"]["session"].as_str().unwrap());
    let prompt = once(&live, &typed, "plugin:jenkins:jenkins");
    assert!(
        prompt.contains("Night Watch. Scope: production") && prompt.contains("Slack channel #ops"),
        "{prompt}"
    );
    assert!(
        prompt.contains("Monitor Jenkins, Night Watch, Slack for lantern-cove. Check the tide job"),
        "{prompt}"
    );
    assert!(
        prompt.contains("Do not change code or external systems"),
        "{prompt}"
    );
}

#[test]
fn bots_heartbeat_help() {
    case("bots-heartbeat-help", &["bots", "heartbeat", "--help"], 0);
}

#[test]
fn a_bots_rule_is_checked_and_starts_trusted() {
    let live = Live::new();
    scout(&live);
    let rule = add(&live, RULE);
    assert_eq!(
        (&rule["bot"], &rule["project"], &rule["guardrail"]),
        (&json!("scout"), &json!("lantern-cove"), &json!("allow"))
    );
    for (wrong, code) in [
        ("name: a, run: ask, prompt: x, bot: nobody", "not_found"),
        ("name: b, run: ask, bot: scout", "invalid_config"),
        ("name: c, run: ask, prompt: x", "invalid_config"),
        (
            "name: d, project: lantern-cove, run: open, goal: x, bot: scout, guardrail: ask",
            "invalid_config",
        ),
    ] {
        let wrong = format!("{{{wrong}, when: cron, cron: '0 9 * * *'}}");
        let args = ["automations", "add", &wrong];
        assert_eq!(refused(&live, &args, &[]).0, code, "{wrong}");
    }
    let listed = live.json(&["automations", "list", "--json"], &[]);
    assert_eq!(listed["data"][0]["bot"], "scout");
    // A bot of no project has its rules in General.
    set(&live, &["project", ""]);
    let general = add(&live, &RULE.replace("tides", "general"));
    assert_eq!(general["project"], "__mesa_general__");
    let shown = live.json(&["bots", "show", "scout", "--json"], &[]);
    let mut rules = [rule, general];
    for rule in &mut rules {
        for none in ["next", "last", "weeklyCost"] {
            rule[none] = Value::Null;
        }
    }
    assert_eq!(shown["data"]["rules"], json!(rules));
}

#[test]
fn a_due_run_asks_the_bot_in_its_home_and_waits_while_it_works() {
    let live = with_claude();
    scheduled(&live);
    add(&live, RULE);
    let (_, listed, _) = live.run(&["automations", "list"], "", &[]);
    assert!(listed.to_lowercase().contains("ask scout"), "{listed}");
    let done = tick(&live)[0].clone();
    assert_eq!(done["status"], "done", "{done}");
    assert_eq!(done["result"]["home"], "started");
    let id = done["result"]["session"].as_str().unwrap().to_owned();
    let typed = format!("typed-{id}");
    assert_eq!(once(&live, &typed, "tides"), "Read the tides\n");
    let rule = live.json(&["bots", "show", "scout", "--json"], &[])["data"]["rules"][0].clone();
    assert_eq!(rule["last"]["status"], "done");
    assert!(rule["next"].is_string(), "{rule}");

    hook(&live, &id, "UserPromptSubmit");
    later(&live);
    let waits = tick(&live)[0].clone();
    assert_eq!(waits["status"], "queued", "{waits}");
    let reason = waits["reason"].as_str().unwrap();
    assert!(
        reason.contains("scout's Home") && reason.contains("working"),
        "{reason}"
    );
    // Due again while it waits, it is asked once.
    later(&live);
    tick(&live);
    assert_eq!(runs(&live).as_array().unwrap().len(), 2);

    hook(&live, &id, "Stop");
    let done = tick(&live)[0].clone();
    assert_eq!(
        (
            &done["status"],
            &done["result"]["session"],
            &done["result"]["home"]
        ),
        (&json!("done"), &json!(id), &json!("open")),
        "{done}"
    );
    let typed = once(&live, &typed, "tides\nRead");
    assert_eq!(typed, "Read the tides\nRead the tides\n");
}

#[test]
fn a_ticket_rule_tells_the_bot_which_ticket() {
    let live = with_claude();
    let rule = add(
        &live,
        "{name: triage, when: ticket, run: ask, bot: scout, prompt: 'Look for duplicates'}",
    );
    let run = json!({"id": "01M9VTEE2KK5FQ6Z7X8X8TJR03", "rule": rule, "status": "queued",
        "trigger": {"kind": "ticket", "at": "2026-01-02T09:00:00.000Z", "value": "jira:LC-1", "view": "Sprint"}});
    let ledger = json!({"installed": true, "observations": {}, "runs": [run]});
    live.write(LEDGER, &ledger.to_string());
    let done = tick(&live)[0].clone();
    let id = done["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{done}"));
    assert_eq!(
        once(&live, &format!("typed-{id}"), "Sprint"),
        "Look for duplicates\n\n[mesa] New ticket jira:LC-1 in view Sprint.\n"
    );
}

#[test]
fn a_rule_that_asks_waits_in_the_inbox() {
    let live = with_claude();
    scheduled(&live);
    add(&live, &RULE.replace('}', ", guardrail: ask}"));
    assert_eq!(tick(&live), json!([]));
    let run = runs(&live)[0].clone();
    assert_eq!(run["status"], "pending");
    let notices = || live.json(&["notifications", "--json"], &[])["data"].to_string();
    assert!(
        notices().contains("scout asks before it runs tides"),
        "{}",
        notices()
    );
    let id = run["id"].as_str().unwrap();
    live.json(&["automations", "approve", id, "--json"], &[]);
    assert!(!notices().contains("asks before"));
    assert_eq!(tick(&live)[0]["status"], "done");
}

#[test]
fn a_bots_rules_follow_its_name_and_stop_with_it() {
    let live = with_claude();
    scheduled(&live);
    add(&live, RULE);
    add(&live, &RULE.replace("tides", "charts"));
    let (id, _) = chat(&live);
    hook(&live, &id, "UserPromptSubmit");
    tick(&live);
    set(&live, &["name", "lookout"]);
    hook(&live, &id, "Stop");
    let done = tick(&live);
    // The Home takes one at a time.
    assert_eq!(
        (&done[0]["status"], &done[1]["status"]),
        (&json!("done"), &json!("queued")),
        "{done}"
    );
    let removed = live.json(&["bots", "remove", "lookout", "--stop", "--json"], &[]);
    assert_eq!(removed["data"]["rulesDisabled"], 2);
    let listed = live.json(&["automations", "list", "--json"], &[])["data"].clone();
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["enabled"] == false && r["bot"] == "lookout"),
        "{listed}"
    );
}

#[test]
fn a_bot_changes_no_rule() {
    let live = Live::new();
    scout(&live);
    add(&live, RULE);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    for args in [
        &["automations", "add", &RULE.replace("tides", "more")][..],
        &["automations", "disable", "tides"],
        &["automations", "remove", "tides"],
        &["automations", "approve", "x"],
    ] {
        let (code, message) = refused(&live, args, &inside("work0001"));
        assert_eq!(code, "usage", "{args:?}");
        assert!(message.contains("is the person's"), "{message}");
    }
}
