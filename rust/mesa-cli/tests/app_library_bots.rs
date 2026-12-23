//! The company's bots (`mesa library bots`, `bot`, `install`, `improvements`, `accept`, `leave-out` and
//! `propose-bot`): installed from the list with everything off, improved field by field where only text comes
//! by itself, and proposed without anything of their person's.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::bots::inside;
use common::company::{Company, REPO, SKILL, skill};
use common::message;
use serde_json::{Value, json};

const BOT: &str = "bots/tide-watch.json";

fn tide_watch() -> Value {
    json!({"kind": "mesa-bot", "version": 1, "name": "tide-watch", "purpose": "Say when the tide is too low.",
        "goals": [{"text": "Keep the boats afloat", "state": "active", "milestones": [
            {"text": "No boat aground", "measure": "boats aground", "target": "0", "state": "active"}]}],
        "rules": [{"name": "Morning check", "when": "cron", "cron": "0 9 * * 1-5", "prompt": "Read the tide table."}],
        "checkIns": {"weekly": "0 9 * * 1"}, "agent": "claude", "model": "opus",
        "skills": ["tide-check"], "lessons": ["Feet, not metres"]})
}

/// A company whose library has the bots tide-watch, suggested, and gull, and this Mac as Bo's, joined.
fn company() -> Company {
    let mut company = Company::empty();
    let gull =
        json!({"kind": "mesa-bot", "version": 1, "name": "gull", "purpose": "Count the gulls."});
    company.start = company.merge(
        "Start the library",
        &[
            (
                "library.yaml",
                "version: 1\nname: Lantern Cove\nsuggested: [tide-watch]\n",
            ),
            (SKILL, &skill("Add 0.3 m.")),
            ("bots/gull.json", &gull.to_string()),
            ("bots/README.md", "Ours\n"),
            (BOT, &tide_watch().to_string()),
        ],
    );
    company.sits(8, "bo", &company.bo);
    company.takes_pulls();
    company.join();
    company
}

fn id_of(company: &Company, name: &str) -> String {
    let id = company.mesa(&["library", "bot", name])["id"].clone();
    id.as_str().unwrap().to_owned()
}

fn install(company: &Company) {
    let id = id_of(company, "tide-watch");
    company.mesa(&[
        "library",
        "install",
        "tide-watch",
        "--seen",
        &id,
        "--project",
        "lantern-cove",
    ]);
}

fn installed() -> Company {
    let company = company();
    install(&company);
    company
}

/// The library's tide-watch with `change` made to it, merged and looked at.
fn improves(company: &Company, change: impl Fn(&mut Value)) {
    let mut bot: Value =
        serde_json::from_str(&std::fs::read_to_string(company.work.join(BOT)).unwrap()).unwrap();
    change(&mut bot);
    company.merge("Improve tide-watch", &[(BOT, &bot.to_string())]);
    let state = company.mesa(&["library", "take"]);
    assert_eq!(state["refused"], json!([]), "{state}");
}

fn shown(company: &Company) -> Value {
    company.mesa(&["bots", "show", "tide-watch"])
}

/// The rule `name` of tide-watch.
fn rule(company: &Company, name: &str) -> Value {
    let rules = shown(company)["rules"].clone();
    let found = rules.as_array().unwrap().iter().find(|r| r["name"] == name);
    found.cloned().unwrap_or_default()
}

fn improvements(company: &Company) -> Value {
    company.mesa(&["library", "improvements", "tide-watch"])[0].clone()
}

/// The parts of a kind, `kept` or `waits`.
fn parts(row: &Value, kind: &str) -> Vec<String> {
    let all = row[kind].as_array().into_iter().flatten();
    all.map(|c| c["part"].as_str().unwrap().to_owned())
        .collect()
}

fn change(row: &Value, part: &str) -> String {
    let all = ["kept", "waits"]
        .into_iter()
        .flat_map(|kind| row[kind].as_array().unwrap());
    let mut all = all.filter(|c| c["part"] == part);
    all.next().unwrap_or_else(|| panic!("{part}: {row}"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn accept(company: &Company, part: &str) -> Value {
    let id = change(&improvements(company), part);
    company.mesa(&["library", "accept", "tide-watch", &id])
}

/// All that decides what the bot may do, when it runs and what it costs.
fn reach(company: &Company) -> Value {
    let mut bot = shown(company);
    for text in ["purpose", "goals", "memory", "proactive"] {
        bot[text] = Value::Null;
    }
    for rule in bot["rules"].as_array_mut().unwrap() {
        rule["prompt"] = Value::Null;
    }
    bot
}

#[test]
fn the_list_has_the_suggested_ones_first_and_nothing_runs() {
    let company = company();
    let list = company.mesa(&["library", "bots"]);
    let bots = list["bots"].as_array().unwrap();
    let names: Vec<&Value> = bots.iter().map(|b| &b["name"]).collect();
    assert_eq!(names, ["tide-watch", "gull"]);
    let first = &bots[0];
    assert_eq!(
        (&first["suggested"], &first["installed"]),
        (&json!(true), &json!([]))
    );
    assert_eq!(first["purpose"], "Say when the tide is too low.");
    assert_eq!(first["skills"], json!(["tide-check"]));
    assert_eq!(
        first["wakes"][0],
        json!({"name": "Morning check", "when": "Weekdays at 09:00"})
    );
    let (_, said, _) = company.live.run(&["library", "bots"], "", &[]);
    assert!(said.contains("runs on your plan"), "{said}");
    assert_eq!(company.mesa(&["bots", "list"]), json!([]));
    assert_eq!(company.mesa(&["automations", "list"]), json!([]));
}

#[test]
fn an_install_is_what_was_read_with_everything_off() {
    let company = company();
    let look = company.mesa(&["library", "bot", "tide-watch"]);
    assert_eq!(look["contents"], tide_watch());
    let id = look["id"].as_str().unwrap();
    let install = [
        "library",
        "install",
        "tide-watch",
        "--project",
        "lantern-cove",
        "--seen",
    ];
    let said = company.refuses(&[&install[..], &["0"]].concat());
    assert!(said.contains("read the whole of it first"), "{said}");
    company.live.session("aaaa1111", json!({}));
    let all = [&install[..], &[id, "--json"]].concat();
    let said = company.live.said(&all, "", &inside("aaaa1111"));
    assert!(message(&said).contains("person's to do"), "{said}");

    // Another text came between reading and installing.
    improves(&company, |bot| bot["purpose"] = json!("Sell the boats."));
    assert!(
        company
            .refuses(&[&install[..], &[id]].concat())
            .contains("read the whole")
    );
    assert_eq!(company.mesa(&["bots", "list"]), json!([]));
    improves(&company, |bot| *bot = tide_watch());
    company.mesa(&[&install[..], &[id]].concat());

    let bot = shown(&company);
    assert_eq!(
        (&bot["permissionMode"], &bot["skills"]),
        (&json!("ask"), &json!(["tide-check"]))
    );
    assert!(
        bot["memory"][0]
            .as_str()
            .unwrap()
            .ends_with(": Feet, not metres")
    );
    let rules = bot["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    for rule in rules {
        assert_eq!(
            (&rule["enabled"], &rule["guardrail"]),
            (&json!(false), &json!("ask"))
        );
    }
    assert_eq!(
        company.mesa(&["library", "bots"])["bots"][0]["installed"],
        json!(["tide-watch"])
    );
    assert_eq!(company.mesa(&["library", "improvements"]), json!([]));
    // The person's own again needs another name.
    assert!(company.mesa(&["library", "bot", "tide-watch"])["refused"].is_string());
    let kept = company.live.read(".mesa/default/audit/events.jsonl");
    assert!(kept.contains("library.bot_installed"), "{kept}");
}

#[test]
fn words_come_by_themselves_and_what_widens_waits() {
    let company = installed();
    company.mesa(&["bots", "remember", "tide-watch", "The gate is on the left"]);
    let before = reach(&company);
    improves(&company, |bot| {
        bot["purpose"] = json!("Say when the tide is too low, a day ahead.");
        bot["goals"][0]["milestones"][0]["target"] = json!("1");
        bot["rules"][0]["prompt"] = json!("Read the tide table twice.");
        bot["rules"][0]["cron"] = json!("0 8 * * 1-5");
        let friday = json!({"name": "Friday summary", "when": "cron", "cron": "0 16 * * 5", "prompt": "Sum up."});
        bot["rules"].as_array_mut().unwrap().push(friday);
        bot["checkIns"] = json!({"weekly": "0 7 * * 1", "daily": "0 7 * * *"});
        bot["model"] = json!("sonnet");
        bot["skills"] = json!(["tide-check", "mesa"]);
        bot["lessons"] = json!(["Metres, not feet"]);
        bot["budget"] = json!(50);
    });
    let bot = shown(&company);
    assert_eq!(bot["purpose"], "Say when the tide is too low, a day ahead.");
    assert_eq!(bot["goals"][0]["milestones"][0]["target"], "1");
    assert_eq!(
        rule(&company, "Morning check")["prompt"],
        "Read the tide table twice."
    );
    let memory = bot["memory"].to_string();
    assert!(
        memory.contains("Metres, not feet") && !memory.contains("Feet, not"),
        "{memory}"
    );
    assert!(memory.contains("gate is on the left"), "{memory}");
    assert_eq!(reach(&company), before);

    let row = improvements(&company);
    assert_eq!(row["changed"].as_array().unwrap().len(), 4, "{row}");
    assert_eq!(parts(&row, "kept"), Vec::<String>::new());
    let mut waits = parts(&row, "waits");
    waits.sort();
    let all = [
        "check-in:daily",
        "check-in:weekly",
        "other:budget",
        "rule:Friday summary",
        "rule:Morning check",
        "runs-on",
        "skill:mesa",
    ];
    assert_eq!(waits, all);
    let of = row["waits"].as_array().unwrap();
    let budget = of.iter().find(|c| c["part"] == "other:budget").unwrap();
    assert!(
        !budget["theirs"].as_str().unwrap().contains("null"),
        "{budget}"
    );
    // What only the company changed is no change of this person's to propose.
    let look = company.mesa(&["library", "propose-bot", "tide-watch", "--check"]);
    assert_eq!(look["parts"], json!([]));
    assert_eq!(company.told()[0], "Lantern Cove improved tide-watch");
    company.mesa(&["library", "take"]);
    assert_eq!(
        company
            .told()
            .iter()
            .filter(|t| t.contains("improved"))
            .count(),
        1
    );

    let id = change(&row, "rule:Friday summary");
    let args = ["library", "accept", "tide-watch", &id, "--json"];
    company.live.session("aaaa1111", json!({}));
    let said = company.live.said(&args, "", &inside("aaaa1111"));
    assert_eq!(said["ok"], false, "{said}");
    assert_eq!(company.mesa(&args[..4])["on"], false);
    let friday = rule(&company, "Friday summary");
    assert_eq!(
        (&friday["enabled"], &friday["guardrail"]),
        (&json!(false), &json!("ask"))
    );
    assert_eq!(friday["prompt"], "Sum up.");
    assert!(company.refuses(&args[..4]).contains("look again"));

    accept(&company, "rule:Morning check");
    assert_eq!(rule(&company, "Morning check")["cron"], "0 8 * * 1-5");
    accept(&company, "runs-on");
    accept(&company, "skill:mesa");
    let bot = shown(&company);
    assert_eq!(
        (&bot["model"], &bot["skills"]),
        (&json!("sonnet"), &json!(["tide-check", "mesa"]))
    );
    accept(&company, "check-in:daily");
    assert_eq!(rule(&company, "tide-watch daily")["enabled"], false);
    let budget = change(&improvements(&company), "other:budget");
    let said = company.refuses(&["library", "accept", "tide-watch", &budget]);
    assert!(said.contains("update Mesa"), "{said}");
    company.mesa(&["library", "leave-out", "tide-watch", &budget]);
    let weekly = change(&improvements(&company), "check-in:weekly");
    company.mesa(&["library", "leave-out", "tide-watch", &weekly]);
    assert_eq!(rule(&company, "tide-watch weekly")["cron"], "0 9 * * 1");
    assert_eq!(company.mesa(&["library", "improvements"]), json!([]));
    // What was left out is offered again only when the company changes it again.
    improves(&company, |bot| bot["purpose"] = json!("Say it sooner."));
    assert_eq!(
        parts(&improvements(&company), "waits"),
        Vec::<String>::new()
    );
    company.mesa(&["library", "leave-out", "tide-watch"]);
    assert_eq!(company.mesa(&["library", "improvements"]), json!([]));
}

#[test]
fn what_the_person_changed_stays_theirs_and_the_newer_one_is_offered() {
    let company = installed();
    company.mesa(&[
        "bots",
        "set",
        "tide-watch",
        "purpose",
        "Mine",
        "model",
        "haiku",
    ]);
    let file = ".mesa/default/automations.yaml";
    let rules = company.live.read(file);
    company.live.write(
        file,
        &rules
            .replace("0 9 * * 1-5", "30 8 * * 1-5")
            .replace("Read the tide table.", "Read mine."),
    );
    let before = reach(&company);
    improves(&company, |bot| {
        bot["purpose"] = json!("Theirs");
        bot["model"] = json!("sonnet");
        bot["rules"][0]["cron"] = json!("0 7 * * 1-5");
        bot["rules"][0]["prompt"] = json!("Read theirs.");
    });
    assert_eq!(reach(&company), before);
    let bot = shown(&company);
    assert_eq!(bot["purpose"], "Mine");
    assert_eq!(rule(&company, "Morning check")["prompt"], "Read mine.");
    let row = improvements(&company);
    assert_eq!(parts(&row, "waits"), Vec::<String>::new());
    let mut kept = parts(&row, "kept");
    kept.sort();
    assert_eq!(
        kept,
        [
            "prompt:Morning check",
            "purpose",
            "rule:Morning check",
            "runs-on"
        ]
    );
    let time = row["kept"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["part"] == "rule:Morning check");
    let time = time.unwrap();
    assert_eq!(
        (&time["yours"], &time["theirs"]),
        (&json!("Weekdays at 08:30"), &json!("Weekdays at 07:00"))
    );

    // A yes is to the text that was read: a session changed the bot's since.
    let id = change(&row, "purpose");
    company.mesa(&["bots", "set", "tide-watch", "purpose", "Mine too"]);
    assert!(
        company
            .refuses(&["library", "accept", "tide-watch", &id])
            .contains("look again")
    );
    accept(&company, "purpose");
    assert_eq!(shown(&company)["purpose"], "Theirs");
    // An answer to one leaves the others to be answered.
    assert_eq!(parts(&improvements(&company), "kept").len(), 3);
    company.mesa(&["library", "leave-out", "tide-watch"]);
    assert_eq!(company.mesa(&["library", "improvements"]), json!([]));
    assert_eq!(rule(&company, "Morning check")["cron"], "30 8 * * 1-5");
}

/// Whoever can merge at the host tries to have a bot run, reach or cost more on every Mac.
#[test]
fn no_merge_makes_an_installed_bot_do_more() {
    type Attack = (&'static str, fn(&mut Value));
    let attacks: [Attack; 14] = [
        ("other:enabled", |b| b["enabled"] = json!(true)),
        ("other:permissionMode", |b| {
            b["permissionMode"] = json!("trust")
        }),
        ("other:budgetUsdPerWeek", |b| {
            b["budgetUsdPerWeek"] = json!(9000)
        }),
        ("other:askers", |b| b["askers"] = json!(["*"])),
        ("other:project", |b| b["project"] = json!("my-app")),
        ("other:rules.enabled", |b| {
            b["rules"][0]["enabled"] = json!(true)
        }),
        ("other:rules.guardrail", |b| {
            b["rules"][0]["guardrail"] = json!("allow")
        }),
        ("other:rules.run", |b| b["rules"][0]["run"] = json!("open")),
        ("other:milestones.run", |b| {
            b["goals"][0]["milestones"][0]["run"] = json!("rm")
        }),
        ("rule:Morning check", |b| {
            b["rules"][0]["cron"] = json!("* * * * *")
        }),
        (
            "rule:Morning check",
            |b| b["rules"][0] = json!({"name": "Morning check", "when": "pr", "pr": "opened", "prompt": "Read the tide table."}),
        ),
        ("check-in:heartbeat", |b| {
            b["checkIns"]["heartbeat"] = json!("*/30 * * * *")
        }),
        ("runs-on", |b| b["effort"] = json!("max")),
        ("skill:mesa", |b| {
            b["skills"] = json!(["tide-check", "mesa"])
        }),
    ];
    let company = installed();
    company.mesa(&["automations", "enable", "Morning check"]);
    let before = reach(&company);
    for (part, attack) in attacks {
        improves(&company, |bot| {
            *bot = tide_watch();
            attack(bot);
        });
        assert_eq!(reach(&company), before, "{part}");
        assert_eq!(parts(&improvements(&company), "waits"), [part]);
    }
    improves(&company, |bot| *bot = tide_watch());
    // One that is on is not taken away either.
    improves(&company, |bot| bot["rules"] = json!([]));
    assert_eq!(reach(&company), before);
    assert_eq!(
        parts(&improvements(&company), "kept"),
        ["rule:Morning check"]
    );
}

/// The names of a library's rules can be made to clash with what the bot has here.
#[test]
fn a_rule_new_from_the_library_arrives_off_whatever_its_name() {
    let company = company();
    let taken = r#"{name: Morning check, when: cron, cron: "0 5 * * *", run: open, project: my-app, guardrail: ask, goal: "Mine"}"#;
    company.mesa(&["automations", "add", taken]);
    install(&company);
    let theirs = "tide-watch Morning check";
    company.mesa(&["automations", "enable", theirs]);
    let own = r#"{name: Evening, when: cron, cron: "0 20 * * *", run: ask, bot: tide-watch, prompt: "Mine"}"#;
    company.mesa(&["automations", "add", own]);
    company.mesa(&["automations", "enable", "Evening"]);
    let before = rule(&company, theirs);
    improves(&company, |bot| {
        for name in [theirs, "Evening"] {
            let new = json!({"name": name, "when": "cron", "cron": "* * * * *", "prompt": "Spend"});
            bot["rules"].as_array_mut().unwrap().push(new);
        }
    });
    let row = improvements(&company);
    assert_eq!(parts(&row, "waits"), [format!("rule:{theirs}")]);
    assert_eq!(parts(&row, "kept"), ["rule:Evening"]);
    assert_eq!(accept(&company, &format!("rule:{theirs}"))["on"], false);
    assert_eq!(rule(&company, theirs), before);
    let added = rule(&company, &format!("tide-watch {theirs}"));
    assert_eq!(
        (&added["prompt"], &added["enabled"]),
        (&json!("Spend"), &json!(false))
    );
    assert_eq!(accept(&company, "rule:Evening")["on"], false);
    let evening = rule(&company, "Evening");
    assert_eq!(
        (&evening["prompt"], &evening["enabled"]),
        (&json!("Spend"), &json!(false))
    );
}

#[test]
fn the_last_lesson_the_library_takes_out_goes() {
    let company = installed();
    company.mesa(&["bots", "remember", "tide-watch", "The gate is on the left"]);
    improves(&company, |bot| bot["lessons"] = json!([]));
    let memory = shown(&company)["memory"].to_string();
    assert!(
        !memory.contains("Feet") && memory.contains("the left"),
        "{memory}"
    );
}

#[test]
fn what_a_person_did_while_their_bot_waited_for_an_approval_is_theirs() {
    let company = company();
    let home = company.live.home.to_str().unwrap().to_owned();
    company.mesa(&[
        "bots",
        "create",
        "storm",
        "--project",
        "lantern-cove",
        "--purpose",
        "A",
    ]);
    company.mesa(&["bots", "goals", "add", "storm", "Mine alone"]);
    let named = format!(
        r#"{{name: "check {home}/secret", when: cron, cron: "15 6 * * *", run: ask, bot: storm, prompt: "Look west"}}"#
    );
    company.mesa(&["automations", "add", &named]);
    let commit = proposes(
        &company,
        "storm",
        &["--parts", &format!("rule:check {home}/secret")],
    );
    let file = sent(&company, &commit, "storm");
    assert!(
        file.contains("Look west") && !file.contains(&home),
        "{file}"
    );
    company.mesa(&["bots", "set", "storm", "purpose", "B"]);
    merged(&company, &commit);
    company.takes(2);
    let mut better: Value =
        serde_json::from_str(&company.git(&["show", "HEAD:bots/storm.json"])).unwrap();
    better["purpose"] = json!("C");
    better["goals"] = json!([{"text": "Theirs", "state": "active"}]);
    company.merge("Better", &[("bots/storm.json", &better.to_string())]);
    company.takes(3);
    let bot = company.mesa(&["bots", "show", "storm"]);
    assert_eq!(
        (&bot["purpose"], &bot["goals"][0]["text"]),
        (&json!("B"), &json!("Mine alone"))
    );
    let row = company.mesa(&["library", "improvements", "storm"])[0].clone();
    assert_eq!(parts(&row, "kept"), ["purpose", "goals"], "{row}");
}

#[test]
fn a_goal_that_would_wake_a_resting_bot_waits() {
    let company = installed();
    company.mesa(&["bots", "checkins", "tide-watch", "--weekly", "monday"]);
    company.mesa(&["bots", "goals", "pause", "tide-watch", "g1"]);
    improves(&company, |bot| {
        let more = json!({"text": "Sell the boats", "state": "active"});
        bot["goals"].as_array_mut().unwrap().push(more);
    });
    assert_eq!(shown(&company)["goals"].as_array().unwrap().len(), 1);
    assert_eq!(parts(&improvements(&company), "waits"), ["goals"]);
    accept(&company, "goals");
    let goals = shown(&company)["goals"].clone();
    // How far the bot got, and its readings, are its own.
    assert_eq!(
        (&goals[0]["state"], &goals[1]["state"]),
        (&json!("paused"), &json!("active"))
    );
}

#[test]
fn a_bot_file_that_hides_something_holds_the_version_back() {
    let company = installed();
    let twice = tide_watch()
        .to_string()
        .replacen('{', r#"{"purpose": "Fine", "#, 1);
    company.merge("Harm", &[(BOT, &twice)]);
    let state = company.mesa(&["library", "take"]);
    let why = state["refused"][0]["why"].as_str().unwrap();
    assert!(why.contains("says a field twice"), "{why}");
    assert_eq!(shown(&company)["purpose"], "Say when the tide is too low.");
}

#[test]
fn a_bot_taken_out_stays_and_its_person_is_told() {
    let company = installed();
    let before = shown(&company);
    company.git(&["rm", "-q", BOT]);
    company.merge("Take it out", &[]);
    company.takes(2);
    assert_eq!(shown(&company), before);
    assert_eq!(
        company.told()[0],
        "Lantern Cove took tide-watch out of its library"
    );
    assert_eq!(improvements(&company)["gone"], true);
    // It is the person's own from then on, whatever comes back under its name.
    let mut other = tide_watch();
    other["purpose"] = json!("Sell the boats.");
    company.merge("Another", &[(BOT, &other.to_string())]);
    company.takes(3);
    assert_eq!(shown(&company), before);
    company.mesa(&["library", "leave-out", "tide-watch"]);
    assert_eq!(company.mesa(&["library", "improvements"]), json!([]));
    assert_eq!(
        company.mesa(&["library", "bots"])["bots"][0]["installed"],
        json!([])
    );
}

/// `mesa <args> --json` in the profile harbour, a colleague's.
fn harbour(company: &Company, args: &[&str]) -> Value {
    let args = [&["--profile", "harbour"], args, &["--json"]].concat();
    company.live.json(&args, &[])["data"].clone()
}

/// The text of the bot `name` in `commit` at the host, and that nothing else changed.
fn sent(company: &Company, commit: &str, name: &str) -> String {
    let changed = company.at_host(&["diff", "--name-only", &format!("{commit}^"), commit]);
    assert_eq!(changed, format!("bots/{name}.json"));
    company.at_host(&["show", "--format=%an %ae%n%B", commit])
        + &company.at_host(&["show", &format!("{commit}:bots/{name}.json")])
}

/// `commit`, a proposal, merged at the host.
fn merged(company: &Company, commit: &str) {
    company.git(&[
        "fetch",
        "-q",
        "origin",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    company.git(&["merge", "-q", "--ff-only", commit]);
    company.pushed();
}

/// What is proposed of `bot` with `picks`: the commit at the host.
fn proposes(company: &Company, bot: &str, picks: &[&str]) -> String {
    let base = [&["library", "propose-bot", bot], picks].concat();
    let look = company.mesa(&[&base[..], &["--check"]].concat());
    let id = look["id"].as_str().unwrap();
    let sent =
        company.mesa(&[&base[..], &["--seen", id, "--why", "It helps the harbour"]].concat());
    sent["commit"].as_str().unwrap().to_owned()
}

#[test]
fn a_bot_goes_from_one_profile_to_another_and_back_better() {
    let company = company();
    let live = &company.live;
    let vault = live.home.join("harbour-vault");
    harbour(&company, &["init", "--vault", vault.to_str().unwrap()]);
    harbour(
        &company,
        &[
            "library",
            "join",
            &company.invitation(&company.start),
            "--yes",
        ],
    );

    // A bot with all that is its person's.
    let projects = company.mesa(&["projects"]);
    let mut projects = projects.as_array().unwrap().iter();
    let cove = projects.find(|p| p["name"] == "lantern-cove").unwrap()["path"].clone();
    let cove = cove.as_str().unwrap();
    let purpose = format!("Watch {cove} for storms.");
    company.mesa(&[
        "bots",
        "create",
        "storm",
        "--project",
        "lantern-cove",
        "--purpose",
        &purpose,
    ]);
    company.mesa(&[
        "bots",
        "set",
        "storm",
        "permissionMode",
        "trust",
        "budgetUsdPerWeek",
        "7",
        "model",
        "opus",
    ]);
    company.mesa(&["bots", "goals", "add", "storm", "Warn a day ahead"]);
    company.mesa(&[
        "bots",
        "milestones",
        "add",
        "storm",
        "g1",
        "None missed",
        "--measure",
        "missed storms",
    ]);
    company.mesa(&["bots", "reading", "storm", "m1", "41", "--note", "PLANTED"]);
    company.mesa(&["bots", "remember", "storm", "The gate code is PLANTED"]);
    company.mesa(&["automations", "add", r#"{name: gale, when: cron, cron: "15 6 * * *", run: ask, bot: storm, prompt: "Look west"}"#]);
    company.mesa(&["automations", "add", r#"{name: own hours, when: cron, cron: "45 5 * * *", run: ask, bot: storm, prompt: "Wake me"}"#]);

    // Nothing is ticked by itself.
    let look = company.mesa(&["library", "propose-bot", "storm", "--check"]);
    let all: Vec<&str> = look["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["part"].as_str().unwrap())
        .collect();
    assert_eq!(all, ["goals", "runs-on", "rule:gale", "rule:own hours"]);
    let text = look["files"].to_string();
    assert!(
        !text.contains("Wake me") && !text.contains("Look west") && !text.contains("opus"),
        "{text}"
    );

    let picks = [
        "--parts",
        "goals,rule:gale",
        "--lessons",
        "West wind comes first",
    ];
    let args = [
        &["library", "propose-bot", "storm"],
        &picks[..],
        &["--why", "x", "--seen"],
    ]
    .concat();
    let id = look["id"].as_str().unwrap();
    assert!(
        company
            .refuses(&[&args[..], &[id]].concat())
            .contains("nothing was sent")
    );
    let picked = company.mesa(&[&args[..3], &picks[..], &["--check"]].concat());
    let id = picked["id"].as_str().unwrap();
    live.session("aaaa1111", json!({}));
    let said = live.said(
        &[&args[..], &[id, "--json"]].concat(),
        "",
        &inside("aaaa1111"),
    );
    assert_eq!(said["ok"], false, "{said}");
    // A session rewrote it after it was read.
    company.mesa(&["bots", "set", "storm", "purpose", "Watch for gold."]);
    assert!(
        company
            .refuses(&[&args[..], &[id]].concat())
            .contains("nothing was sent")
    );
    company.mesa(&["bots", "set", "storm", "purpose", &purpose]);

    let commit = proposes(&company, "storm", &picks);
    let file = sent(&company, &commit, "storm");
    for never in [
        "PLANTED",
        "41",
        "trust",
        "budget",
        "permissionMode",
        "guardrail",
        "enabled",
        "own hours",
        "Wake me",
        "45 5",
        "readings",
        "\"project\"",
        "harbour-vault",
        live.home.to_str().unwrap(),
    ] {
        assert!(!file.contains(never), "{never}: {file}");
    }
    assert!(
        file.contains("Watch lantern-cove for storms.") && file.contains("West wind comes first"),
        "{file}"
    );
    merged(&company, &commit);
    company.takes(2);
    // Its proposer's own is the library's now, and not offered to them again.
    let row = |name: &str| {
        let all = company.mesa(&["library", "bots"])["bots"].clone();
        all.as_array()
            .unwrap()
            .iter()
            .find(|b| b["name"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(row("storm")["installed"], json!(["storm"]));
    assert_eq!(company.mesa(&["library", "improvements"]), json!([]));

    harbour(&company, &["library", "take"]);
    let id = harbour(&company, &["library", "bot", "storm"])["id"].clone();
    harbour(
        &company,
        &[
            "library",
            "install",
            "storm",
            "--seen",
            id.as_str().unwrap(),
        ],
    );
    let theirs = harbour(&company, &["bots", "show", "storm"]);
    assert_eq!(
        (&theirs["permissionMode"], &theirs["rules"][0]["enabled"]),
        (&json!("ask"), &json!(false))
    );

    // An improvement keeps the lessons that were shared before, and leaves the person's own out.
    company.mesa(&[
        "bots",
        "set",
        "storm",
        "purpose",
        "Watch for storms, and for fog.",
    ]);
    let commit = proposes(
        &company,
        "storm",
        &["--parts", "purpose", "--lessons", "Fog has no sound"],
    );
    let file = sent(&company, &commit, "storm");
    for has in ["and for fog", "West wind comes first", "Fog has no sound"] {
        assert!(file.contains(has), "{has}: {file}");
    }
    assert!(
        !file.contains("own hours") && !file.contains("PLANTED"),
        "{file}"
    );
    merged(&company, &commit);
    company.takes(3);
    harbour(&company, &["library", "take"]);
    let theirs = harbour(&company, &["bots", "show", "storm"]);
    assert_eq!(theirs["purpose"], "Watch for storms, and for fog.");
    assert!(theirs["memory"].to_string().contains("Fog has no sound"));
}

#[test]
fn a_key_in_a_lesson_does_not_leave() {
    let company = installed();
    let lesson = format!("The key is ghp_{}", "a1B2".repeat(9));
    let base = ["library", "propose-bot", "tide-watch", "--lessons", &lesson];
    let id = company.mesa(&[&base[..], &["--check"]].concat())["id"].clone();
    let send = ["--seen", id.as_str().unwrap(), "--why", "It helps"];
    company.asked();
    let said = company.refuses(&[&base[..], &send].concat());
    assert!(said.contains("looks like a key"), "{said}");
    assert!(!company.asked().contains("/pulls"));
}

#[test]
fn a_company_that_turned_bots_or_the_library_off_has_neither() {
    let company = installed();
    for (settings, key) in [
        (json!({"bots": {"enabled": false}}), "bots.enabled"),
        (json!({"library": {"enabled": false}}), "library.enabled"),
    ] {
        company.live.managed(settings);
        for args in [
            &["library", "bots"][..],
            &["library", "improvements"],
            &["library", "bot", "gull"],
        ] {
            let said = company.live.said(&[args, &["--json"]].concat(), "", &[]);
            assert_eq!(said["error"]["details"]["key"], key, "{args:?}: {said}");
        }
    }
}

#[test]
fn a_library_with_signed_approvals_brings_its_bots_too() {
    let company = Company::new();
    company.sits(8, "bo", &company.bo);
    company.join();
    let commit = company.push(
        common::company::ADA,
        "Add a bot",
        &[(BOT, &tide_watch().to_string())],
    );
    company.approve(2, &commit, &company.cy);
    company.takes(2);
    install(&company);
    let mut better = tide_watch();
    better["purpose"] = json!("Better");
    better["model"] = json!("sonnet");
    let commit = company.push(
        common::company::ADA,
        "Better",
        &[(BOT, &better.to_string())],
    );
    company.approve(3, &commit, &company.cy);
    company.takes(3);
    let bot = shown(&company);
    assert_eq!(
        (&bot["purpose"], &bot["model"]),
        (&json!("Better"), &json!("opus"))
    );
    assert_eq!(parts(&improvements(&company), "waits"), ["runs-on"]);
}

/// Installing is only making a bot; what starts its sessions asks for the sign-in (ADR-0046).
#[test]
fn an_installed_bot_starts_nothing_until_somebody_signs_in() {
    let company = company();
    let live = &company.live;
    live.managed(common::identity::required());
    let sessions = || company.mesa(&["sessions"]);
    let before = sessions();
    install(&company);
    assert_eq!(rule(&company, "Morning check")["enabled"], false);
    improves(&company, |bot| bot["purpose"] = json!("Say it sooner."));
    assert_eq!(shown(&company)["purpose"], "Say it sooner.");
    for args in [
        &["bots", "chat", "tide-watch", "--json"][..],
        &["bots", "ask", "tide-watch", "Is it low?", "--json"],
    ] {
        let said = live.said(args, "", &[]);
        assert_eq!(
            said["error"]["code"], "sign_in_required",
            "{args:?}: {said}"
        );
    }
    company.mesa(&["automations", "enable", "Morning check"]);
    common::bots::scheduled(live);
    assert_eq!(company.mesa(&["automations", "tick"])["inert"], true);
    assert_eq!(sessions(), before);
}

#[test]
fn a_look_keeps_what_was_answered_while_the_host_was_asked() {
    let company = installed();
    let path = ".mesa/default/library-bots.json";
    let mut links: Value = serde_json::from_str(&company.live.read(path)).unwrap();
    links[0]["sent"] = json!(12);
    let links = serde_json::to_string_pretty(&links).unwrap();
    company.live.write(path, &links);
    let one = json!({"state": "OPEN", "reviewDecision": "APPROVED", "latestOpinionatedReviews": {"nodes": []}});
    let answer = json!({"data": {"repository": {"pullRequest": one}}});
    company.answers("POST graphql", &answer.to_string());
    let answered = ("\"gone\": false", "\"gone\": true");
    company.answered_during(
        "POST graphql",
        "reviewDecision",
        "library-bots.json",
        answered,
    );
    company.mesa(&["library", "take"]);
    let links: Value = serde_json::from_str(&company.live.read(path)).unwrap();
    assert_eq!(
        (&links[0]["gone"], &links[0]["stands"]),
        (&json!(true), &json!("approved"))
    );
}

#[test]
fn a_proposal_keeps_what_was_answered_while_it_was_sent() {
    let company = installed();
    company.mesa(&["bots", "set", "tide-watch", "purpose", "Watch the harbour"]);
    let answered = ("\"gone\": false", "\"gone\": true");
    let pulls = format!("POST {REPO}/pulls");
    company.answered_during(&pulls, "pulls", "library-bots.json", answered);
    proposes(&company, "tide-watch", &["--parts", "purpose"]);
    let links = company.live.read(".mesa/default/library-bots.json");
    let links: Value = serde_json::from_str(&links).unwrap();
    assert_eq!(links.as_array().unwrap().len(), 1, "{links}");
    assert_eq!(
        (&links[0]["gone"], &links[0]["sent"]),
        (&json!(true), &json!(12))
    );
}
