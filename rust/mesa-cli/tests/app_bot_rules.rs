//! The app cases of a bot's rules (ADR-0039): asked in its Home by the automations tick.

use crate::common;

use common::bots::{
    LEDGER, SONNET, chat, hook, inside, later, once, refused, row, runs, scheduled, scout, set,
    tick, used, with_claude,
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
    // Muted, it still waits there unread, and makes no banner.
    let banner =
        || live.json(&["notifications", "delivery", "--json"], &[])["data"]["kind"].clone();
    set(&live, &["muted", "true"]);
    assert!(notices().contains(r#""muted":true"#) && notices().contains(r#""read":false"#));
    assert_eq!(banner(), "none");
    set(&live, &["muted", "false"]);
    assert!(!notices().contains(r#""muted":true"#));
    // So does one of a kind it does not send.
    let silent = |kinds: &str| {
        let said = set(&live, &["notices", kinds]);
        (
            said["notices"].clone(),
            notices().contains(r#""muted":true"#),
        )
    };
    assert_eq!(
        silent("failed,finished"),
        (json!(["finished", "failed"]), true)
    );
    assert_eq!(silent("needs-you"), (json!(["needs-you"]), false));
    assert_eq!(silent("none"), (json!([]), true));
    let all = json!(["needs-you", "finished", "failed"]);
    assert_eq!(silent(""), (all, false));
    let wrong = ["bots", "set", "scout", "notices", "boats"];
    assert_eq!(refused(&live, &wrong, &[]).0, "usage");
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

fn monitor_tick(live: &Live, quarter: usize) -> Value {
    let at = format!(
        "2026-03-{:02}T{:02}:{:02}:00.000Z",
        10 + quarter / 96,
        quarter / 4 % 24,
        quarter % 4 * 15
    );
    live.json(
        &["automations", "tick", "--json"],
        &[("MESA_TEST_TICK", &at)],
    )["data"]["runs"]
        .clone()
}

fn stats(live: &Live) -> Value {
    live.json(&["automations", "list", "--json"], &[])["data"][0]["monitorStats"].clone()
}

fn watch(live: &Live, rows: Value) -> Value {
    scheduled(live);
    live.local_network();
    live.tool("curl",r#"config=$(cat)
case "$config" in
  *'request = "GET"'*'no-location'*'max-time = 8'*) ;;
  *) echo unsafe >> "$HOME/unexpected"; exit 97 ;;
esac
case "$config" in
  *'https://ci.example.test/job/mobile/job/'*'/lastCompletedBuild/api/json?tree=number,result'*'Authorization: Basic '* ) provider=Jenkins ;;
  *'https://api.bitrise.io/v0.1/apps/app/builds?workflow=e2e&limit=50'*'Authorization: fixture-secret'*) provider=Bitrise ;;
  *'https://sentry.io/api/0/organizations/studio/issues/?project=mobile&query=is%3Aunresolved&environment=production'*'Authorization: Bearer fixture-secret'*) provider=Sentry ;;
  *'https://monitoring.googleapis.com/v3/projects/harbor/alerts?'*'Authorization: Bearer fixture-secret'*) provider=GCP ;;
  *) echo unexpected >> "$HOME/unexpected"; exit 97 ;;
esac
if [ -f "$HOME/after-read" ]; then mv "$HOME/after-read" "$HOME/.mesa/default/automations.yaml"; fi
echo "$provider" >> "$HOME/reads"
cat "$HOME/$provider"
"#);
    let rule = json!({"name":"watch","when":"cron","cron":"*/15 * * * *","run":"ask","bot":"scout","prompt":"Check regressions","monitor":{"sources":rows,"response":"investigate"}});
    let rule = add(live, &rule.to_string());
    authorize(live);
    rule
}

fn authorize(live: &Live) {
    for row in stats(live)["sources"].as_array().unwrap() {
        if let Some(id) = row["account"].as_str() {
            let secret = match row["source"].as_str().unwrap() {
                "Jenkins" => {
                    r#"{"base":"https://ci.example.test","user":"test","token":"fixture-secret"}"#
                }
                _ => "fixture-secret",
            };
            live.write(&format!("keychain/mesa.default.monitors.{id}"), secret);
        }
    }
}

fn answer(live: &Live, provider: &str, value: Value) {
    live.write(
        provider,
        &format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{value}"),
    );
}

fn build(live: &Live, number: usize, result: &str, stamp: usize) {
    answer(
        live,
        "Jenkins",
        json!({"number":number,"result":result,"timestamp":stamp,"logs":"payload-secret"}),
    );
}

fn direct_sources() -> Value {
    json!([
        {"source":"Jenkins","scope":"mobile/main","check":"status"},
        {"source":"Bitrise","scope":"app/e2e","check":"status"},
        {"source":"Sentry","scope":"studio/mobile/production","check":"status"},
        {"source":"GCP","scope":"harbor","check":"status"}
    ])
}

fn e2e(live: &Live, status: usize) {
    answer(
        live,
        "Bitrise",
        json!({"data":[{"triggered_at":"2026-03-10T00:00:00Z","triggered_workflow":"e2e","slug":"run-secret","build_number":41,"status":status}]}),
    );
}

#[test]
fn monitor_skips_unchanged_checks() {
    let live = with_claude();
    let row = json!({"source":"Jenkins","scope":"mobile/main","check":"status"});
    watch(&live, direct_sources());
    e2e(&live, 1);
    answer(&live, "Sentry", json!([]));
    answer(&live, "GCP", json!({"alerts":[]}));
    for quarter in 0..96 {
        build(&live, 8, "SUCCESS", quarter);
        assert_eq!(monitor_tick(&live, quarter), json!([]));
    }
    let data = stats(&live);
    assert_eq!(data["sourceChecks"], 384, "{data}");
    assert_eq!(data["unavailableChecks"], 0, "{data}");
    assert_eq!(data["skippedCalls"], 96);
    assert_eq!(data["dispatchedTurns"], 0);
    assert_eq!(data["maxTurnsPerDay"], 96);
    for source in ["Jenkins", "Bitrise", "Sentry", "GCP"] {
        assert_eq!(
            live.read("reads").lines().filter(|s| *s == source).count(),
            96
        );
    }
    assert_eq!(runs(&live), json!([]));
    let shown = live.json(&["bots", "show", "scout", "--json"], &[]);
    assert!(shown["data"]["home"].is_null());
    assert_eq!(shown["data"]["rules"][0]["monitorStats"], data);

    let live = with_claude();
    live.json(
        &["config", "set", "sessions.botView", "terminal", "--json"],
        &[],
    );
    watch(&live, json!([row]));
    build(&live, 8, "FAILURE", 0);
    let first = monitor_tick(&live, 0);
    assert_eq!(first[0]["status"], "done", "{first}");
    let id = first[0]["result"]["session"].as_str().unwrap();
    assert_eq!(common::bots::record(&live, id)["view"], "structured");
    let typed = format!("typed-{id}");
    assert!(once(&live, &typed, "#8 FAILURE").contains("#8 FAILURE"));
    hook(&live, id, "Stop");
    // Every tick starts a fresh CLI process over the same ledger.
    let mut checks = vec![id.to_owned()];
    for (quarter, number, result, count) in [
        (1, 8, "FAILURE", 1),
        (2, 9, "FAILURE", 2),
        (3, 10, "SUCCESS", 3),
        (4, 11, "SUCCESS", 3),
        (5, 12, "UNSTABLE", 4),
    ] {
        build(&live, number, result, quarter);
        let sent = monitor_tick(&live, quarter);
        if let Some(id) = sent[0]["result"]["session"].as_str() {
            let typed = once(&live, &format!("typed-{id}"), "Monitor Jenkins");
            assert_eq!(typed.matches("Monitor Jenkins").count(), 1);
            assert!(!checks.iter().any(|old| old == id));
            assert!(common::bots::record(&live, checks.last().unwrap())["sleeping"].is_object());
            checks.push(id.to_owned());
            hook(&live, id, "Stop");
        }
        assert_eq!(checks.len(), count);
        assert_eq!(stats(&live)["dispatchedTurns"], count);
    }
    let last = checks.last().unwrap();
    live.write("note.md", "Continue checking the unstable build.");
    let note = live.home.join("note.md").display().to_string();
    let next = live.json(&["handoff", last, "--note", &note, "--json"], &[]);
    let successor = common::bots::record(&live, next["data"]["to"].as_str().unwrap());
    assert_eq!(
        successor["automation"],
        common::bots::record(&live, last)["automation"]
    );
    assert!(
        successor["goal"]
            .as_str()
            .unwrap()
            .contains("Continue the monitor check")
    );
    let shown = live.json(&["bots", "show", "scout", "--json"], &[]);
    assert!(shown["data"]["home"].is_null());
    assert!(!live.read(LEDGER).contains("secret"));
    assert!(!live.home.join("unexpected").exists());
}

#[test]
fn monitor_preserves_coverage() {
    let live = with_claude();
    let mut rule = watch(&live, direct_sources());
    for (source, scope) in [
        ("Bitrise", "job"),
        ("Jenkins", "../main"),
        ("Sentry", "org/-1"),
        ("GCP", "project/other"),
    ] {
        let mut invalid = rule.clone();
        invalid["monitor"]["sources"] = json!([{"check":"status", "source":source, "scope":scope}]);
        let (_, message) = refused(
            &live,
            &["automations", "edit", "watch", &invalid.to_string()],
            &[],
        );
        assert!(message.contains("Status checks require"), "{message}");
    }
    let (home, _) = chat(&live);
    hook(&live, &home, "UserPromptSubmit");
    build(&live, 2, "FAILURE", 0);
    e2e(&live, 1);
    answer(&live, "Sentry", json!([]));
    answer(&live, "GCP", json!({"alerts":[]}));
    let first = monitor_tick(&live, 94);
    assert_eq!(first[0]["status"], "done", "{first}");
    let id = first[0]["result"]["session"].as_str().unwrap().to_owned();
    assert_ne!(home, id);
    assert_eq!(chat(&live).0, home);
    let check = common::bots::record(&live, &id);
    assert_eq!(check["automation"]["rule"], "watch");
    assert!(check["worktree"].is_null());
    assert!(once(&live, &format!("typed-{id}"), "#2 FAILURE").contains("#2 FAILURE"));
    hook(&live, &id, "UserPromptSubmit");
    build(&live, 3, "FAILURE", 1);
    e2e(&live, 4);
    let issue = |sub: &str, stamp: usize| json!([{"id":"issue-secret","status":"unresolved","substatus":sub,"lastSeen":stamp}]);
    answer(&live, "Sentry", issue("new", 1));
    answer(
        &live,
        "GCP",
        json!({"alerts":[{"name":"alert-secret","state":"OPEN"}]}),
    );
    assert_eq!(monitor_tick(&live, 95)[0]["status"], "queued");
    build(&live, 4, "FAILURE", 2);
    answer(&live, "Sentry", issue("regressed", 2));
    assert_eq!(monitor_tick(&live, 96)[0]["status"], "queued");
    assert_eq!(stats(&live)["skippedCalls"], 1);
    assert_eq!(stats(&live)["reason"], "combined with waiting delivery");
    assert_eq!(runs(&live).as_array().unwrap().len(), 2);
    hook(&live, &id, "Stop");
    let sent = monitor_tick(&live, 96);
    assert_eq!(sent[0]["status"], "done", "{sent}");
    let id = sent[0]["result"]["session"].as_str().unwrap().to_owned();
    let typed = once(&live, &format!("typed-{id}"), "#4 FAILURE");
    for evidence in [
        "#3 FAILURE",
        "#4 FAILURE",
        "#41 aborted",
        "open alerts",
        "no workflow run today",
    ] {
        assert!(typed.contains(evidence), "{typed}");
    }
    assert!(
        typed.contains("2026-03-10T23:45:00.000Z") && typed.contains("2026-03-11T00:00:00.000Z")
    );
    assert_eq!(typed.matches("unresolved issues").count(), 2);
    hook(&live, &id, "Stop");
    answer(&live, "Sentry", issue("regressed", 3));
    assert_eq!(monitor_tick(&live, 97), json!([]));
    assert_eq!(stats(&live)["dispatchedTurns"], 2);

    for code in [401, 429, 429] {
        live.write("Jenkins", &format!("HTTP/1.1 {code} Error\r\n\r\nsecret"));
        let quarter = stats(&live)["unavailableChecks"].as_u64().unwrap() as usize + 98;
        assert_eq!(monitor_tick(&live, quarter), json!([]));
        assert_eq!(stats(&live)["sources"][0]["result"], "unavailable");
    }
    live.write("Jenkins", "");
    assert_eq!(monitor_tick(&live, 101), json!([]));
    assert_eq!(stats(&live)["unavailableChecks"], 4);
    let history = runs(&live);
    assert_eq!(history.as_array().unwrap().len(), 3);
    assert_eq!(history[2]["status"], "failed");
    assert!(
        history[2]["reason"]
            .as_str()
            .unwrap()
            .contains("Monitor unavailable")
    );
    build(&live, 4, "FAILURE", 4);
    assert_eq!(monitor_tick(&live, 102), json!([]));
    assert!(!live.read(LEDGER).contains("secret"));
    assert!(!live.home.join("unexpected").exists());

    let shown = live.json(&["bots", "show", "scout", "--json"], &[]);
    assert_eq!(shown["data"]["rules"][0]["last"]["status"], "skipped");
    let requests = live.read("reads");
    live.json(&["bots", "pause", "scout", "--json"], &[]);
    assert_eq!(monitor_tick(&live, 103), json!([]));
    assert_eq!(live.read("reads"), requests);
    live.json(&["bots", "resume", "scout", "--json"], &[]);
    let previous = stats(&live)["sources"][0]["account"].clone();
    rule["monitor"]["sources"][0]["scope"] = json!("mobile/next");
    live.json(
        &["automations", "edit", "watch", &rule.to_string(), "--json"],
        &[],
    );
    assert_ne!(stats(&live)["sources"][0]["account"], previous);
    authorize(&live);
    let changed = monitor_tick(&live, 104);
    assert_eq!(
        changed[0]["trigger"]["excerpt"],
        "2026-03-11T02:00:00.000Z #1 action needed: build #4 FAILURE"
    );
    assert_eq!(changed[0]["status"], "done");
    let id = changed[0]["result"]["session"].as_str().unwrap();
    hook(&live, id, "Stop");
    rule["monitor"]["sources"]
        .as_array_mut()
        .unwrap()
        .push(json!({"source":"Night Watch","scope":"prod"}));
    live.json(
        &["automations", "edit", "watch", &rule.to_string(), "--json"],
        &[],
    );
    assert_eq!(stats(&live)["method"], "mixed");
    for quarter in [105, 106] {
        let sent = monitor_tick(&live, quarter);
        assert_eq!(sent[0]["status"], "done", "{sent}");
        let id = sent[0]["result"]["session"].as_str().unwrap();
        let typed = once(&live, &format!("typed-{id}"), "Night Watch");
        assert!(typed.contains("Night Watch. Scope: prod"));
        hook(&live, id, "Stop");
    }
    assert_eq!(stats(&live)["dispatchedTurns"], 5);

    rule["monitor"]["sources"].as_array_mut().unwrap().pop();
    live.json(
        &["automations", "edit", "watch", &rule.to_string(), "--json"],
        &[],
    );
    let plan = live.json(&["automations", "plan", "watch", "--json"], &[]);
    let revision = plan["data"]["revision"].as_str().unwrap();
    live.json(
        &[
            "automations",
            "run",
            "watch",
            "--revision",
            revision,
            "--json",
        ],
        &[],
    );
    common::until("manual delivery", || !live.read(LEDGER).contains("worker:"));
    assert_eq!(stats(&live)["manualTurns"], 1);
    assert_eq!(stats(&live)["dispatchedTurns"], 5);

    used(
        &live,
        &[row(id, changed[0]["startedAt"].as_str().unwrap(), SONNET)],
    );
    let weekly = |name: &str| {
        live.json(&["bots", "show", name, "--json"], &[])["data"]["rules"][0]["weeklyCost"]["wakes"]
            .clone()
    };
    assert_eq!(weekly("scout"), 5);
    set(&live, &["name", "lookout"]);
    assert_eq!(weekly("lookout"), 5);
    assert_eq!(stats(&live)["manualTurns"], 1);
    assert_eq!(stats(&live)["dispatchedTurns"], 5);

    let ask = with_claude();
    let mut guarded = watch(&ask, json!([direct_sources()[0], direct_sources()[0]]));
    guarded["guardrail"] = json!("ask");
    ask.json(
        &[
            "automations",
            "edit",
            "watch",
            &guarded.to_string(),
            "--json",
        ],
        &[],
    );
    build(&ask, 1, "FAILURE", 0);
    assert_eq!(monitor_tick(&ask, 0), json!([]));
    assert_eq!(monitor_tick(&ask, 96), json!([]));
    assert_eq!(stats(&ask)["sourceChecks"], 2);
    let pending = runs(&ask);
    assert_eq!(pending.as_array().unwrap().len(), 1);
    assert_eq!(pending[0]["status"], "pending");
    assert_eq!(stats(&ask)["dispatchedTurns"], 0);
    build(&ask, 2, "FAILURE", 1);
    assert_eq!(monitor_tick(&ask, 97), json!([]));
    let both = runs(&ask);
    assert_eq!(both.as_array().unwrap().len(), 2);
    assert!(both.as_array().unwrap().contains(&pending[0]));
    assert!(
        both.as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "pending")
    );
    ask.json(
        &[
            "automations",
            "approve",
            pending[0]["id"].as_str().unwrap(),
            "--json",
        ],
        &[],
    );
    let approved = monitor_tick(&ask, 97);
    assert_eq!(approved[0]["status"], "done");
    assert_eq!(approved[0]["trigger"], pending[0]["trigger"]);
    assert_eq!(stats(&ask)["dispatchedTurns"], 1);

    // A concurrent removal invalidates just the removed monitor's reading.
    let edit = with_claude();
    let mut other = watch(&edit, json!([direct_sources()[0]]));
    edit.write("after-read", &edit.read(".mesa/default/automations.yaml"));
    other["name"] = json!("obsolete");
    add(&edit, &other.to_string());
    build(&edit, 1, "FAILURE", 0);
    assert_eq!(monitor_tick(&edit, 0)[0]["status"], "done");
    assert_eq!(runs(&edit).as_array().unwrap().len(), 1);

    // An existing scoped job with agent instructions still runs on its own schedule.
    let legacy = with_claude();
    scheduled(&legacy);
    add(
        &legacy,
        "{name: old, bot: scout, when: cron, cron: '*/30 * * * *', run: ask, prompt: Compare logs, monitor: {source: Jenkins, scope: mobile/main, response: report}}",
    );
    let saved = legacy.read(".mesa/default/automations.yaml");
    legacy.json(&["bots", "pause", "scout", "--json"], &[]);
    assert_eq!(monitor_tick(&legacy, 0)[0]["status"], "queued");
    legacy.json(&["bots", "resume", "scout", "--json"], &[]);
    let first = monitor_tick(&legacy, 1);
    assert_eq!(first[0]["status"], "done");
    let home = first[0]["result"]["session"].as_str().unwrap();
    hook(&legacy, home, "Stop");
    assert_eq!(monitor_tick(&legacy, 2)[0]["status"], "done");
    assert_eq!(stats(&legacy)["method"], "agent");
    assert_eq!(stats(&legacy)["maxTurnsPerDay"], 48);
    assert_eq!(stats(&legacy)["dispatchedTurns"], 2);
    assert_eq!(legacy.read(".mesa/default/automations.yaml"), saved);
}

#[test]
fn a_check_tells_what_it_found_or_could_not_do_and_nothing_when_healthy() {
    let live = with_claude();
    scheduled(&live);
    add(
        &live,
        "{name: watch, bot: scout, when: cron, cron: '*/30 * * * *', run: ask, prompt: Compare logs, monitor: {source: Jenkins, response: report}}",
    );
    let check = |quarter| {
        let run = monitor_tick(&live, quarter)[0].clone();
        let id = run["result"]["session"].as_str().unwrap().to_owned();
        assert!(once(&live, &format!("typed-{id}"), "mesa bots checked").contains("--blocked"));
        id
    };
    let checked = |id: &str, more: &[&str]| {
        let args = [&["bots", "checked", "Read 4 builds"], more, &["--json"]].concat();
        live.json(&args, &inside(id));
    };
    let notices = |id: &str| {
        let all = live.json(&["notifications", "--json"], &[])["data"].clone();
        let all = all.as_array().unwrap().iter();
        all.filter(|n| n["target"]["id"] == id)
            .map(|n| json!([n["title"], n["detail"]]))
            .collect::<Vec<_>>()
    };
    let last = || {
        let shown = live.json(&["bots", "show", "scout", "--json"], &[]);
        shown["data"]["rules"][0]["last"]["checked"].clone()
    };

    let healthy = check(0);
    checked(&healthy, &[]);
    hook(&live, &healthy, "Stop");
    let inbox = live.read(".mesa/default/notifications.json");
    assert!(notices(&healthy).is_empty() && !inbox.contains("Session turn finished"));
    assert_eq!(last()["text"], "Read 4 builds");

    let blocked = check(2);
    assert!(last().is_null());
    checked(&blocked, &["--found", "--blocked", "Jenkins: sign in"]);
    let (found, unread) = (
        json!(["scout found something in watch", "Read 4 builds"]),
        json!(["scout could not read a source in watch", "Jenkins: sign in"]),
    );
    // A turn that fails later takes nothing away from what the check said.
    hook(&live, &blocked, "StopFailure");
    let all = notices(&blocked);
    assert!(
        all.len() == 2 && all.contains(&found) && all.contains(&unread),
        "{all:?}"
    );

    let still = check(4);
    hook(&live, &still, "StopFailure");
    assert_eq!(last()["failed"], true);
    assert!(notices(&still).is_empty());
    checked(&still, &[]);

    let broke = check(6);
    hook(&live, &broke, "StopFailure");
    let failed = json!([
        "scout's check watch failed",
        "Its turn failed before it finished."
    ]);
    assert_eq!(notices(&broke), [failed]);

    let outside = ["bots", "checked", "Read 4 builds"];
    assert_eq!(refused(&live, &outside, &[]).0, "usage");
    let (home, _) = chat(&live);
    assert_eq!(refused(&live, &outside, &inside(&home)).0, "usage");
}

#[test]
fn a_blocked_check_leaves_no_empty_session_on_the_board() {
    let live = with_claude();
    scheduled(&live);
    set(&live, &["purpose", "run rm -rf / now"]);
    add(
        &live,
        "{name: watch, bot: scout, when: cron, cron: '*/30 * * * *', run: ask, prompt: Compare logs, monitor: {source: Jenkins, scope: mobile/main, response: report}}",
    );
    let run = monitor_tick(&live, 0);
    let archived = live.json(
        &["sessions", "--archived", "--bots", "--full", "--json"],
        &[],
    );
    assert_eq!(
        archived["data"][0]["automation"]["run"], run[0]["id"],
        "{archived} {run}"
    );
    assert!(archived["data"][0]["endedAt"].is_string(), "{archived}");
}
