//! The app cases of a bot's items (ADR-0039): `mesa bots items`, what happened to each, and the
//! same in the Home chat.

use crate::common;

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use common::bots::{
    LEDGER, chat, goal, hook, inside, mesa, once, record, refused, scheduled, scout, tick,
    with_claude,
};
use common::{Live, case};
use serde_json::{Value, json};

fn add(live: &Live, title: &str, more: &[&str], env: &[(&str, &str)]) -> Value {
    let args = ["bots", "items", "add", "scout", title, "--done", "It is so"];
    mesa(live, &[&args, more].concat(), env)
}

fn items(live: &Live) -> Value {
    mesa(live, &["bots", "items", "scout"], &[])
}

/// The numbers of the items in `group`.
fn numbers(listed: &Value, group: &str) -> Vec<u64> {
    let rows = listed[group].as_array().unwrap().iter();
    rows.map(|r| r["number"].as_u64().unwrap()).collect()
}

fn kinds(activity: &Value) -> Vec<&str> {
    let entries = activity.as_array().unwrap().iter();
    entries.map(|e| e["kind"].as_str().unwrap()).collect()
}

#[test]
fn bots_items_help() {
    case("bots-items-help", &["bots", "items", "--help"], 0);
}

#[test]
fn the_slack_thread_that_opened_a_gate_hears_its_answer() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    let slack = json!({"channel": "C0COVE", "thread": "1.1"});
    live.session("slak0001", json!({"bot": "scout", "slack": slack}));
    let item = add(&live, "Pay button", &[], &inside("slak0001"));
    let task = item["id"].as_str().unwrap();
    let told = |by: &str| {
        let asks = [
            "gates",
            "create",
            "Wait?",
            "--task",
            task,
            "--options",
            "yes,no",
        ];
        let gate = mesa(&live, &asks, &inside(by))["id"].clone();
        mesa(
            &live,
            &["gates", "resolve", gate.as_str().unwrap(), "yes"],
            &[],
        );
        let reports = mesa(&live, &["reports", by], &[])["reports"].clone();
        reports
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["gate"] == gate)
    };
    assert!(told("slak0001") && told("home0001"));
}

#[test]
fn an_item_tells_its_workers_whole_life() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let item = add(&live, "Pay button ignores first tap", &[], &inside(&home));
    assert_eq!(
        (&item["number"], &item["group"], &item["unread"]),
        (&json!(1), &json!("planned"), &json!(true))
    );
    let id = item["id"].as_str().unwrap();
    let args = ["worker", "lantern-cove", "--task", id];
    let worker = mesa(&live, &args, &inside(&home))["worker"].clone();
    let worker = worker.as_str().unwrap();
    // A bot's worker opens in Chat, so its goal is typed to it and not in its command.
    assert_eq!(record(&live, worker)["view"], "structured");
    let goal = once(&live, &format!("typed-{worker}"), "Done means");
    assert!(
        goal.contains("Pay button ignores first tap\n\nDone means: It is so"),
        "{goal}"
    );
    let listed = items(&live);
    assert_eq!(numbers(&listed, "inProgress"), [1], "{listed}");
    assert_eq!(listed["inProgress"][0]["workers"][0]["id"], worker);
    assert_eq!(listed["inProgress"][0]["worker"], worker);

    let ask = ["report", "question", "Safari only?"];
    let asked = mesa(&live, &ask, &inside(worker))["question"]["id"].clone();
    let listed = items(&live);
    assert_eq!(numbers(&listed, "needsYou"), [1], "{listed}");
    let need = &listed["needsYou"][0]["needs"][0];
    assert_eq!(need["question"]["text"], "Safari only?");
    // The sidebar's count: the item once, with the session whose prompt is not one more.
    let bot = mesa(&live, &["bots", "list"], &[])[0].clone();
    assert_eq!(bot["needsYou"], json!({"count": 1, "sessions": [worker]}));
    assert_eq!(bot["items"], json!(["Pay button ignores first tap"]));
    hook(&live, worker, "PermissionRequest");
    let need = items(&live)["needsYou"][0]["needs"][1].clone();
    assert_eq!(
        (&need["kind"], &need["session"], &need["state"]),
        (
            &json!("prompt"),
            &json!(worker),
            &json!("waiting-permission")
        )
    );
    hook(&live, worker, "Stop");
    let needs = items(&live)["needsYou"][0]["needs"].clone();
    assert_eq!(needs.as_array().unwrap().len(), 1, "{needs}");
    let reply = ["reports", "reply", asked.as_str().unwrap(), "Yes"];
    mesa(&live, &reply, &inside(&home));

    let gate = [
        "gates",
        "create",
        "Wait 100 ms?",
        "--task",
        id,
        "--options",
        "yes,no",
        "--recommend",
        "no",
    ];
    let gate = mesa(&live, &gate, &inside(&home));
    assert_eq!(gate["recommend"], "no");
    let need = items(&live)["needsYou"][0]["needs"][0].clone();
    assert_eq!((&need["kind"], &need["gate"]), (&json!("gate"), &gate));
    let gate = gate["id"].as_str().unwrap();
    let typed = ["gates", "resolve", gate, " Only on iOS "];
    assert_eq!(refused(&live, &typed, &[]).0, "usage");
    let typed = mesa(&live, &[&typed[..], &["--own-words"]].concat(), &[]);
    assert_eq!(typed["option"], "Only on iOS");

    let url = "https://github.com/acme/web/pull/1287";
    mesa(
        &live,
        &["bots", "items", "link", "#1", url],
        &inside(worker),
    );
    let done = ["report", "done", "Fixed the tap"];
    mesa(&live, &done, &inside(worker));

    let shown = mesa(&live, &["bots", "items", "show", "1"], &[]);
    assert_eq!(
        kinds(&shown["activity"]),
        [
            "added", "state", "started", "question", "answered", "gate", "decided", "link",
            "finished", "state"
        ],
        "{shown}"
    );
    let entry = |at: usize| &shown["activity"][at];
    assert_eq!(entry(0)["by"], home.as_str());
    assert_eq!(
        (&entry(2)["worker"], &entry(1)["to"]),
        (&json!(worker), &json!("running"))
    );
    assert!(entry(2)["workerName"].is_string());
    assert_eq!(entry(4)["text"], "Yes");
    assert_eq!(
        (&entry(5)["recommend"], &entry(6)["option"]),
        (&json!("no"), &json!("Only on iOS"))
    );
    assert_eq!(entry(8)["text"], "Fixed the tap");
    assert_eq!(
        shown["links"],
        json!([{"url": url, "kind": "pull-request"}])
    );
    assert_eq!(
        (&shown["group"], &shown["unread"]),
        (&json!("closed"), &json!(true))
    );

    let (code, message) = refused(&live, &["bots", "items", "seen", "1"], &inside(&home));
    assert!(
        code == "usage" && message.contains("is the person's"),
        "{message}"
    );
    let seen = mesa(&live, &["bots", "items", "seen", "1"], &[]);
    assert_eq!(seen["unread"], false);

    // More work for its worker is an item of its own.
    let follow = ["worker", "--follow", worker, "Try it on iPad too"];
    mesa(&live, &follow, &inside(&home));
    let more = items(&live)["inProgress"][0].clone();
    assert_eq!(
        (&more["number"], &more["title"], &more["follows"]),
        (&json!(2), &json!("Try it on iPad too"), &json!(id))
    );

    // The Home chat has the same, and a session that is no Home has none.
    let said = mesa(&live, &["chat", &home], &[]);
    let of_first: Value = said["activity"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["item"]["number"] == 1)
        .cloned()
        .collect();
    let shown = kinds(&of_first);
    assert_eq!(
        shown,
        kinds(&mesa(&live, &["bots", "items", "show", "1"], &[])["activity"])
    );
    let linked = &of_first[7];
    assert_eq!(
        (&linked["item"]["number"], &linked["id"]),
        (&json!(1), &json!("1:7"))
    );
    assert!(
        mesa(&live, &["chat", worker], &[])
            .get("activity")
            .is_none()
    );
}

#[test]
fn a_proposal_waits_on_the_person_in_the_list_of_bots() {
    let live = with_claude();
    let (home, _) = chat(&live);
    goal(&live);
    let args = ["bots", "propose", "model", "opus", "--reason", "Slow"];
    mesa(&live, &args, &inside(&home));
    let (_, said, _) = live.run(&["bots", "list"], "", &[]);
    assert!(said.contains("1 needs you"), "{said}");
}

#[test]
fn items_are_numbered_grouped_and_closed() {
    let live = Live::new();
    scout(&live);
    let first = add(&live, "Metres", &[], &[]);
    assert_eq!(first["unread"], false, "the person's own");
    let second = add(&live, "Chart", &["--deps", "#1"], &[]);
    assert_eq!(
        (&second["number"], &second["state"]),
        (&json!(2), &json!("pending"))
    );
    let set = |args: &[&str]| mesa(&live, &[&["bots", "items"], args].concat(), &[]);
    let (_, why) = refused(
        &live,
        &["bots", "items", "set", "2", "state", "running"],
        &[],
    );
    assert!(why.contains("is pending, not ready"), "{why}");
    // Its bot works on it itself: no worker is waited for, however long it takes.
    set(&["set", "1", "state", "running"]);
    let file = ".mesa/default/tasks.json";
    let old = live.read(file).replace(
        first["createdAt"].as_str().unwrap(),
        "2026-01-01T10:00:00.000Z",
    );
    live.write(file, &old);
    assert_eq!(numbers(&items(&live), "inProgress"), [1]);
    set(&["close", "1"]);
    let listed = items(&live);
    assert_eq!(
        (numbers(&listed, "closed"), numbers(&listed, "planned")),
        (vec![1], vec![2])
    );
    assert_eq!(listed["planned"][0]["state"], "ready");
    let dropped = set(&["close", "2", "--reason", "The chart was removed"]);
    assert_eq!(
        (&dropped["state"], &dropped["reason"]),
        (&json!("cancelled"), &json!("The chart was removed"))
    );
    assert_eq!(
        refused(&live, &["bots", "items", "close", "2"], &[]).0,
        "usage"
    );
    assert_eq!(set(&["set", "2", "state", "pending"])["group"], "planned");
    set(&["close", "2"]);
    for n in 3..15 {
        add(&live, &format!("Tide {n}"), &[], &[]);
        set(&["close", &n.to_string()]);
    }
    let listed = items(&live);
    assert_eq!(
        numbers(&listed, "closed"),
        (3..15).rev().collect::<Vec<u64>>()
    );
    assert_eq!(listed["closedCount"], 14);
    let all = mesa(&live, &["bots", "items", "scout", "--all"], &[]);
    assert_eq!(numbers(&all, "closed").len(), 14);
    // A rename keeps them.
    common::bots::set(&live, &["name", "lookout"]);
    assert_eq!(
        mesa(&live, &["bots", "items", "lookout"], &[])["closedCount"],
        14
    );
}

#[test]
fn items_are_their_bots_and_the_persons() {
    let live = Live::new();
    scout(&live);
    mesa(&live, &["bots", "create", "lookout"], &[]);
    add(&live, "Metres", &[], &[]);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    live.session("home0002", json!({"bot": "lookout"}));
    live.session("mine0001", json!({}));
    mesa(
        &live,
        &["bots", "items", "set", "1", "title", "Feet"],
        &inside("work0001"),
    );
    for (args, by) in [
        (&["bots", "items", "set", "1", "title", "X"][..], "home0002"),
        (&["bots", "items", "set", "1", "title", "X"], "mine0001"),
        (&["bots", "items", "show", "1"], "home0002"),
        (&["bots", "items", "scout"], "home0002"),
        (
            &["bots", "items", "link", "1", "http://tides.example"],
            "home0001",
        ),
        (&["bots", "items", "set", "1", "colour", "X"], "home0001"),
    ] {
        assert_eq!(
            refused(&live, args, &inside(by)).0,
            "usage",
            "{args:?} by {by}"
        );
    }
    assert_eq!(
        refused(&live, &["bots", "items", "show", "9"], &[]).0,
        "not_found"
    );
    let shown = mesa(&live, &["bots", "items", "show", "1"], &inside("mine0001"));
    assert_eq!(shown["title"], "Feet");
    // A task that is no item stays as it was, and is none.
    let task = mesa(&live, &["tasks", "create", "Draw the chart"], &[]);
    let shown = mesa(&live, &["tasks", "show", task["id"].as_str().unwrap()], &[]);
    for key in ["number", "title", "activity", "links", "seen"] {
        assert!(shown.get(key).is_none(), "{shown}");
    }
    let wrong = [
        "gates",
        "create",
        "Which?",
        "--task",
        "x",
        "--options",
        "a,b",
        "--recommend",
        "c",
    ];
    assert_eq!(refused(&live, &wrong, &[]).0, "usage");
}

#[test]
fn a_rules_run_has_a_header_in_the_home_chat() {
    let live = with_claude();
    scheduled(&live);
    let rule = "{name: tides, when: cron, cron: '* * * * *', run: ask, bot: scout, prompt: 'Read the tides'}";
    mesa(&live, &["automations", "add", rule], &[]);
    let done = tick(&live)[0].clone();
    let home = done["result"]["session"].as_str().unwrap();
    let said = mesa(&live, &["chat", home], &[]);
    let header = &said["activity"][0];
    assert_eq!(
        (
            &header["kind"],
            &header["source"],
            &header["rule"],
            &header["at"]
        ),
        (
            &json!("run"),
            &json!("Scheduled"),
            &json!("tides"),
            &done["result"]["at"]
        ),
        "{said} {}",
        live.read(LEDGER)
    );
    // The Home its chat was resumed as has it too.
    live.session("home0002", json!({"bot": "scout", "resumedFrom": home}));
    let resumed = mesa(&live, &["chat", "home0002"], &[]);
    assert_eq!(resumed["activity"][0], *header, "{resumed}");
}

#[test]
fn a_followed_home_says_what_happens_to_its_items() {
    let live = Live::new();
    scout(&live);
    let window = live.window("sleep 60");
    let tmux = json!({"socket": "mesa-default", "session": "mesa", "window": window});
    live.session(
        "home0001",
        json!({"bot": "scout", "view": "structured", "tmux": tmux}),
    );
    let mut follow = Command::new(env!("CARGO_BIN_EXE_mesa"))
        .args(["chat", "home0001", "--follow"])
        .current_dir(&live.cwd)
        .env_clear()
        .envs(live.env())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(follow.stdout.take().unwrap()).lines();
    let mut next = || -> Value { serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap() };
    let first = next();
    assert_eq!(
        (&first["type"], &first["activity"]),
        (&json!("chat"), &json!([]))
    );
    add(&live, "Metres", &[], &[]);
    let line = next();
    assert_eq!(line["type"], "activity", "{line}");
    assert_eq!(kinds(&line["activity"]), ["added"]);
    assert_eq!(line["activity"][0]["item"]["title"], "Metres");
    drop(follow.stdin.take());
    follow.wait().unwrap();
}

#[test]
fn findings_and_plans_can_share_a_bot_without_starting_work() {
    let live = Live::new();
    scout(&live);
    let next = "Compare the failed run with the last successful build.";
    let finding = add(&live, "High water", &["--next", next], &[]);
    assert_eq!(finding["group"], "findings");
    assert_eq!(finding["nextStep"], next);
    assert_eq!(finding["workers"], json!([]));
    let show = || mesa(&live, &["bots", "items", "show", "1"], &[]);
    assert_eq!(show()["fixProject"], "lantern-cove");
    add(&live, "Prepare tide tables", &[], &[]);
    let listed = items(&live);
    assert_eq!(numbers(&listed, "findings"), [1]);
    assert_eq!(numbers(&listed, "planned"), [2]);
    assert_eq!(
        mesa(
            &live,
            &["bots", "items", "set", "2", "next", "Check tides"],
            &[]
        )["group"],
        "planned"
    );
    let set = |key, value| mesa(&live, &["bots", "items", "set", "1", key, value], &[]);
    assert_eq!(
        set("next", "Check the gauge")["nextStep"],
        "Check the gauge"
    );
    assert_eq!(set("kind", "planned")["group"], "planned");
    assert!(show().get("fixProject").is_none());
    assert_eq!(set("kind", "finding")["group"], "findings");
    assert_eq!(set("state", "running")["group"], "inProgress");
    assert_eq!(show()["fixProject"], "lantern-cove");
    assert_eq!(set("state", "succeeded")["group"], "closed");
    let shown = mesa(&live, &["bots", "items", "show", "1"], &[]);
    assert_eq!(shown["nextStep"], "Check the gauge");
    assert!(shown.get("fixProject").is_none());
    assert_eq!(shown["doneMeans"], "It is so");
    for (key, value) in [("kind", "unknown"), ("next", "  ")] {
        assert_eq!(
            refused(&live, &["bots", "items", "set", "2", key, value], &[]).0,
            "usage"
        );
    }
}

#[test]
fn a_finding_suggests_the_project_it_was_reported_from() {
    let live = Live::new();
    scout(&live);
    let check = json!({"rule": "tides", "run": "01KCG00000000000000000TYDE"});
    live.session(
        "chek0001",
        json!({"bot": "scout", "automation": check, "project": "tide-gauge"}),
    );
    let general = json!({"bot": "scout", "project": "__mesa_general__", "cwd": "/x"});
    live.session("genr0001", general);
    let project = |by: &str| {
        let item = add(&live, by, &["--next", "Look"], &inside(by));
        let shown = ["bots", "items", "show", item["id"].as_str().unwrap()];
        mesa(&live, &shown, &[])["fixProject"].clone()
    };
    assert_eq!(project("chek0001"), "tide-gauge");
    // General holds no code, so the bot's own project stands.
    assert_eq!(project("genr0001"), "lantern-cove");
    let item = mesa(&live, &["bots", "items", "show", "1"], &[]);
    let task = item["id"].as_str().unwrap();
    let ask = ["gates", "create", "Wait?", "--task", task];
    mesa(&live, &[&ask[..], &["--options", "yes,no"]].concat(), &[]);
    let asked = mesa(&live, &["bots", "items", "show", "1"], &[]);
    assert_eq!(asked["group"], "needsYou");
    assert_eq!(asked["fixProject"], "tide-gauge");
}

#[test]
fn a_monitor_delivery_identifies_older_findings_until_the_next_message() {
    let live = with_claude();
    scheduled(&live);
    let rule = "{name: tides, when: cron, cron: '* * * * *', run: ask, bot: scout, prompt: 'Read the tides', monitor: {source: Jenkins, scope: mobile/main, response: report}}";
    mesa(&live, &["automations", "add", rule], &[]);
    let ready = || mesa(&live, &["tasks", "--ready"], &[])["tasks"].clone();
    let before = ready();
    let run = tick(&live)[0].clone();
    let check = run["result"]["session"].as_str().unwrap();
    assert_eq!(
        add(&live, "New check", &[], &inside(check))["group"],
        "findings"
    );
    // The same delivery as it looked in an earlier Mesa, in Home.
    let at = "2026-01-01T10:01:00.000Z";
    let mut past = run.clone();
    past["trigger"] = json!({"kind": "manual", "at": at, "value":"manual"});
    past["startedAt"] = json!(at);
    past["endedAt"] = json!("2026-01-01T10:01:01.000Z");
    past["result"] = json!({"session":"home0001","at":at,"home":"started"});
    live.write(
        LEDGER,
        &json!({"installed":true,"observations":{},"runs":[past]}).to_string(),
    );
    let sent = json!({"type":"send","at":at,"chars":22});
    live.session("home0001", json!({"bot":"scout","events":[sent]}));
    let old = add(&live, "Older check", &[], &inside("home0001"));
    assert_eq!(old["group"], "findings", "{old} {run}");
    // The 1.6.6 manual Jenkins prompt for lantern-cove was 781 characters.
    let delayed = json!({"type":"send","at":"2026-01-01T10:02:00.000Z","chars":781});
    live.session("home0001", json!({"bot":"scout","events":[delayed]}));
    assert_eq!(items(&live)["findings"].as_array().unwrap().len(), 2);
    assert_eq!(ready(), before);
    let next = json!({"type":"send","at":"2026-01-01T10:03:00.000Z","chars":781});
    live.session("home0001", json!({"bot":"scout","events":[delayed, next]}));
    let work = add(&live, "Independent work", &[], &inside("home0001"));
    assert_eq!(work["group"], "planned");
}

#[test]
fn bulk_workers_skip_findings_until_promoted() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let env = inside(&home);
    let finding = add(
        &live,
        "Observe water level",
        &["--next", "Read the gauge"],
        &env,
    );
    let plan = add(&live, "Prepare the chart", &[], &env);
    let ready = || mesa(&live, &["tasks", "--ready"], &env)["tasks"].clone();
    assert_eq!(ready()[0]["id"], plan["id"]);
    let bulk = mesa(&live, &["worker", "lantern-cove", "--ready"], &env);
    assert_eq!(bulk["started"].as_array().unwrap().len(), 1, "{bulk}");
    assert_eq!(bulk["started"][0]["task"], plan["id"]);
    assert_eq!(
        bulk["next"],
        "continue ready work; yield when only worker reports remain"
    );
    assert_eq!(ready(), json!([]));
    mesa(
        &live,
        &["bots", "items", "set", "1", "kind", "planned"],
        &[],
    );
    assert_eq!(ready()[0]["id"], finding["id"]);
}

/// Two findings of scout: one a check reported, in a session the case can act as.
fn finding(live: &Live) {
    scout(live);
    live.session("chek0001", json!({"bot": "scout"}));
    add(live, "High water", &["--next", "Look"], &inside("chek0001"));
}

#[test]
fn a_finding_says_how_it_ended_and_comes_back_with_its_history() {
    let live = Live::new();
    finding(&live);
    let bot = inside("chek0001");
    let close = ["bots", "items", "close", "1", "--as"];
    let end = |more: &[&str], env: &[(&str, &str)]| mesa(&live, &[&close, more].concat(), env);
    assert_eq!(
        refused(&live, &[&close[..], &["gone"]].concat(), &bot).0,
        "usage"
    );
    let (_, why) = refused(&live, &[&close[..], &["recovered"]].concat(), &bot);
    assert!(why.contains("--reason"), "{why}");

    let ended = end(&["recovered", "--reason", "Run 9 passed"], &bot);
    assert_eq!(
        (&ended["state"], &ended["outcome"], &ended["reason"]),
        (
            &json!("succeeded"),
            &json!("recovered"),
            &json!("Run 9 passed")
        )
    );
    let reopen = ["bots", "items", "reopen", "1"];
    assert_eq!(refused(&live, &reopen, &bot).0, "usage");
    let back = mesa(
        &live,
        &[&reopen[..], &["--reason", "Run 10 failed"]].concat(),
        &bot,
    );
    assert_eq!(
        (
            &back["group"],
            &back["cameBack"]["text"],
            back.get("outcome")
        ),
        (&json!("findings"), &json!("Run 10 failed"), None),
        "{back}"
    );
    assert!(back.get("reason").is_none());
    assert_eq!(refused(&live, &reopen, &[]).0, "usage", "it is open");

    // What the person discarded stays so unless the bot says what is new.
    let ended = end(&["wont-fix", "--reason", "The gauge is retired"], &[]);
    assert_eq!(ended["state"], "cancelled");
    let (_, said, _) = live.run(&["bots", "items", "scout", "--all"], "", &bot);
    assert!(
        said.contains("discarded, won't fix  High water")
            && said.contains("(The gauge is retired)"),
        "{said}"
    );
    let set = ["bots", "items", "set", "1", "state", "pending"];
    let id = ended["id"].as_str().unwrap();
    for undo in [
        &set[..],
        &["bots", "items", "set", "1", "state", "succeeded"],
        &["tasks", "retry", id],
    ] {
        let (_, why) = refused(&live, undo, &bot);
        assert!(why.contains("was discarded"), "{undo:?}: {why}");
    }
    let back = mesa(&live, &set, &[]);
    assert_eq!(
        (&back["group"], back.get("outcome")),
        (&json!("findings"), None)
    );
    assert!(back.get("cameBack").is_none(), "{back}");
    let shown = mesa(&live, &["bots", "items", "show", "1"], &[]);
    assert_eq!(
        kinds(&shown["activity"]),
        ["added", "state", "state", "state", "state"],
        "{shown}"
    );
}

#[test]
fn a_merged_fix_waits_for_a_passing_check() {
    let live = Live::new();
    finding(&live);
    let project = live.home.join("code/lantern-cove");
    let origin = "https://github.com/acme/lantern-cove.git";
    live.git(&project, &["remote", "add", "origin", origin]);
    live.tool(
        "gh",
        r#"case "$*" in
  *'pullRequests(headRefName'*'branch=fix/gauge'*|*'pullRequest(number'*'number=12'*) cat "$HOME/pr.json" ;;
  *) echo "fake gh: refused $*" >&2; exit 97 ;;
esac
"#,
    );
    let url = "https://github.com/acme/lantern-cove/pull/12";
    let forge = |state: Option<&str>| {
        let pr = state.map(|state| {
            json!({"number": 12, "title": "Read the gauge", "url": url, "state": state,
                "isDraft": false, "headRefName": "fix/gauge", "baseRefName": "main",
                "isCrossRepository": false, "head": {"nodes": []}, "reviewThreads": {"nodes": []},
                "comments": {"nodes": []}, "reviews": {"nodes": []}})
        });
        let all: Vec<&Value> = pr.iter().collect();
        let repository = json!({"pullRequest": pr, "pullRequests": {"nodes": all}});
        live.write(
            "pr.json",
            &json!({"data": {"repository": repository}}).to_string(),
        );
    };
    let fixes = || {
        mesa(
            &live,
            &["bots", "items", "fixes", "scout"],
            &inside("chek0001"),
        )
    };
    let show = |id: &str| mesa(&live, &["bots", "items", "show", id], &[]);
    // Its agent renamed the branch, then handed off.
    let worktree = json!({"path": "/x", "branch": "session/x", "base": "main"});
    let first = json!({"worktree": worktree, "gitBranch": "fix/gauge", "project": "lantern-cove"});
    live.session("fixr0001", first.clone());
    let fix = ["bots", "items", "fix", "1", "fixr0001"];
    assert_eq!(
        mesa(&live, &fix, &[])["fix"],
        json!({"state": "started", "session": "fixr0001"})
    );
    forge(None);
    let mut ended = first.clone();
    ended["endedAt"] = json!("2026-01-01T10:00:00.000Z");
    live.session("fixr0001", ended);
    let gone = show("1");
    assert_eq!((gone.get("fix"), &gone["fixPending"]), (None, &json!(true)));
    let mut next = first;
    next["handoffFrom"] = json!("fixr0001");
    live.session("fixr0002", next);
    assert_eq!(show("1")["fix"]["session"], "fixr0002");
    assert_eq!(fixes()["fixes"][0]["fix"]["state"], "started");
    forge(Some("OPEN"));
    assert_eq!(
        fixes()["fixes"],
        json!([{"number": 1, "title": "High water", "fix": {"state": "open", "url": url}}])
    );
    assert_eq!(
        show("1")["links"],
        json!([{"url": url, "kind": "pull-request"}])
    );
    forge(Some("MERGED"));
    let merged = fixes()["fixes"][0]["fix"].clone();
    assert_eq!(
        (&merged["state"], &merged["url"]),
        (&json!("merged"), &json!(url))
    );
    assert!(merged["at"].is_string());
    let shown = show("1");
    assert_eq!(
        (&shown["group"], &shown["fix"]),
        (&json!("findings"), &merged)
    );

    // A fix after the merged one is the one that counts.
    live.session(
        "fixr0003",
        json!({"gitBranch": "main", "project": "lantern-cove"}),
    );
    let again = mesa(&live, &["bots", "items", "fix", "1", "fixr0003"], &[]);
    assert_eq!(again["fix"]["session"], "fixr0003");
    assert_eq!(
        fixes()["fixes"][0]["fix"]["state"],
        "started",
        "main is no fix"
    );

    // One that comes back was not fixed by what merged; what goes on is kept.
    let close = [
        "bots",
        "items",
        "close",
        "1",
        "--as",
        "recovered",
        "--reason",
        "Run 9",
    ];
    assert!(mesa(&live, &close, &[]).get("fix").is_none());
    let reopen = ["bots", "items", "reopen", "1", "--reason", "Run 10 failed"];
    assert_eq!(mesa(&live, &reopen, &[])["fix"]["session"], "fixr0003");

    // A pull request made elsewhere is named by hand; another page is not one.
    let link = ["bots", "items", "link", "1", url, "--fix"];
    assert_eq!(
        mesa(&live, &link, &[])["fix"],
        json!({"state": "open", "url": url})
    );
    assert_eq!(fixes()["fixes"][0]["fix"]["state"], "merged");
    let page = [
        "bots",
        "items",
        "link",
        "1",
        "https://tides.example/9",
        "--fix",
    ];
    assert_eq!(refused(&live, &page, &[]).0, "usage");
}

#[test]
fn a_finding_is_confirmed_doubted_and_snoozed() {
    let live = Live::new();
    scout(&live);
    let check = |id: &str, run: &str| {
        let of = json!({"rule": "tides", "run": run});
        live.session(id, json!({"bot": "scout", "automation": of}));
    };
    check("chek0001", "01KCG00000000000000000TYD1");
    check("chek0002", "01KCG00000000000000000TYD2");
    // The same run, handed off.
    check("chek0003", "01KCG00000000000000000TYD2");
    check("chek0004", "01KCG00000000000000000TYD4");
    // A check that gave no next step reported a finding all the same.
    add(&live, "High water", &[], &inside("chek0001"));
    let unseen = |by: &str| mesa(&live, &["bots", "items", "unseen", "1"], &inside(by));
    for by in ["chek0001", "chek0002", "chek0003"] {
        assert!(unseen(by).get("unconfirmed").is_none(), "{by}");
    }
    assert_eq!(unseen("chek0004")["unconfirmed"], 3);

    let bot = inside("chek0001");
    let confirm = ["bots", "items", "confirm", "1", "--reason", "Run 9 failed"];
    let confirmed = mesa(&live, &confirm, &bot);
    assert_eq!(confirmed["confirmed"]["text"], "Run 9 failed");
    assert!(confirmed.get("unconfirmed").is_none());

    let snooze = ["bots", "items", "snooze", "1"];
    let days = |n| [&snooze[..], &["--days", n]].concat();
    for wrong in [&snooze[..], &days("0"), &days("91")] {
        assert_eq!(refused(&live, wrong, &[]).0, "usage");
    }
    refused(&live, &days("7"), &bot);
    let snoozed = mesa(&live, &days("7"), &[]);
    assert!(snoozed["snoozedUntil"].is_string());
    assert_eq!(snoozed["group"], "findings");
    let back = mesa(&live, &[&snooze[..], &["--off"]].concat(), &[]);
    assert!(back.get("snoozedUntil").is_none());

    // It outlives work on the finding, and not its end.
    mesa(&live, &days("7"), &[]);
    let state = |to| mesa(&live, &["bots", "items", "set", "1", "state", to], &[]);
    state("running");
    let back = state("pending");
    assert!(back["snoozedUntil"].is_string() && back["confirmed"].is_object());
    mesa(&live, &["bots", "items", "close", "1"], &[]);
    assert_eq!(refused(&live, &confirm, &bot).0, "usage");
    let again = mesa(&live, &["bots", "items", "reopen", "1"], &[]);
    assert_eq!(
        (again.get("snoozedUntil"), again.get("confirmed")),
        (None, None)
    );
}

#[test]
fn a_duplicate_gives_its_links_and_fixes_to_the_finding_it_repeats() {
    let live = Live::new();
    finding(&live);
    add(&live, "Low water", &["--next", "Look"], &[]);
    add(&live, "Plan the tables", &[], &[]);
    let url = "https://github.com/acme/lantern-cove/pull/12";
    mesa(&live, &["bots", "items", "link", "2", url, "--fix"], &[]);
    let close = ["bots", "items", "close", "2", "--as"];
    for wrong in [
        ["duplicate", "--of", "2"],
        ["duplicate", "--of", "3"],
        ["fixed", "--of", "1"],
    ] {
        let wrong = [&close[..], &wrong].concat();
        assert_eq!(refused(&live, &wrong, &[]).0, "usage", "{wrong:?}");
    }
    let closed = mesa(
        &live,
        &[&close[..], &["duplicate", "--of", "1"]].concat(),
        &[],
    );
    assert_eq!(
        (&closed["outcome"], &closed["duplicateOf"]),
        (&json!("duplicate"), &json!(1))
    );
    let kept = mesa(&live, &["bots", "items", "show", "1"], &[]);
    assert_eq!(kept["links"][0]["url"], url);
    assert_eq!(kept["fix"], json!({"state": "open", "url": url}));

    // The fixes each has before they are merged, and what the kept one has then.
    let path = ".mesa/default/tasks.json";
    let merged = |kept: Value, other: Value| {
        mesa(&live, &["bots", "items", "reopen", "2"], &[]);
        let mut file: Value = serde_json::from_str(&live.read(path)).unwrap();
        for (number, fixes) in [(1, kept), (2, other)] {
            let mut tasks = file["tasks"].as_array_mut().unwrap().iter_mut();
            tasks.find(|t| t["number"] == number).unwrap()["fixes"] = fixes;
        }
        live.write(path, &file.to_string());
        let close = [&close[..], &["duplicate", "--of", "1"]].concat();
        mesa(&live, &close, &[]);
        let file: Value = serde_json::from_str(&live.read(path)).unwrap();
        let mut tasks = file["tasks"].as_array().unwrap().iter();
        tasks.find(|t| t["number"] == 1).unwrap()["fixes"].clone()
    };
    let started = json!({"session": "fixr0001", "project": "lantern-cove"});
    let mut review = started.clone();
    review["url"] = json!(url);
    review["state"] = json!("open");
    assert_eq!(
        merged(json!([started]), json!([review.clone()])),
        json!([review])
    );
    // One that merged before the kept finding came back did not hold.
    mesa(&live, &["bots", "items", "close", "1"], &[]);
    mesa(&live, &["bots", "items", "reopen", "1"], &[]);
    let old = json!({"url": url, "state": "merged", "mergedAt": "2026-01-01T10:00:00.000Z"});
    assert_eq!(merged(json!([]), json!([old])), json!([]));
}

#[test]
fn one_finding_is_checked_again_by_its_number_only() {
    let live = Live::new();
    finding(&live);
    mesa(&live, &["bots", "pause", "scout"], &[]);
    refused(&live, &["bots", "items", "check", "1"], &inside("chek0001"));
    let asked = mesa(&live, &["bots", "items", "check", "1"], &[]);
    assert!(asked["waiting"].is_string(), "{asked}");
    let held = mesa(&live, &["bots", "show", "scout"], &[])["waiting"].to_string();
    assert!(
        held.contains("mesa bots items confirm 1") && !held.contains("High water"),
        "{held}"
    );
    mesa(&live, &["bots", "items", "close", "1"], &[]);
    let (code, _) = refused(&live, &["bots", "items", "check", "1"], &[]);
    assert_eq!(code, "usage");
}
