//! The app cases of bot teams: made whole or not at all, each role held to what it may do, work that goes
//! round by handing it over, one budget, and the whole team removed.

use crate::common;

use common::bots::{SONNET, done, inside, mesa, refused, row, set, used, with_claude};
use common::{Live, now};
use serde_json::{Value, json};

const SMALL: [&str; 9] = [
    "team",
    "create",
    "Tide team",
    "--project",
    "lantern-cove",
    "--budget",
    "30",
    "--kind",
    "small",
];

fn names(rows: &Value) -> Vec<&str> {
    let rows = rows.as_array().unwrap().iter();
    rows.map(|row| row["name"].as_str().unwrap()).collect()
}

/// The id of `bot`'s Home.
fn home(live: &Live, bot: &str) -> String {
    done(live, &["chat", bot])["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn a_team_is_shown_first_then_made_whole_with_its_group() {
    let live = with_claude();
    let dry = done(&live, &[&SMALL[..], &["--dry-run"]].concat());
    assert_eq!(
        (&dry["made"], names(&dry["members"])),
        (&json!(false), vec!["lead", "developer", "reviewer"])
    );
    assert_eq!(names(&done(&live, &["list"])), ["scout"]);

    let args = [
        &SMALL[..7],
        &[
            "--without",
            "designer,tester",
            "--names",
            "developer=reef",
            "--shared",
        ],
    ]
    .concat();
    done(&live, &args);
    let bot = |name: &str| done(&live, &["show", name]);
    let developer = bot("reef");
    assert_eq!(
        (&developer["permissionMode"], &developer["maxWorkers"],),
        (&json!("trust"), &json!(2))
    );
    let group = done(&live, &["groups", "show", "Tide team"]);
    assert_eq!(
        (
            &group["lead"],
            &group["members"],
            &group["budgetUsdPerWeek"],
            &group["team"]
        ),
        (
            &json!("lead"),
            &json!(["lead", "reef", "reviewer"]),
            &json!(30),
            &json!(true)
        )
    );
}

#[test]
fn every_role_runs_on_mesas_default_agent_or_the_one_chosen() {
    let live = with_claude();
    let runs = |more: &[&str]| {
        let dry = done(&live, &[&SMALL[..], more, &["--dry-run"]].concat());
        let members = dry["members"].as_array().unwrap().iter();
        let agents: Vec<String> = members
            .map(|m| {
                let model = m["model"].as_str().unwrap_or_default();
                format!("{} {model}", m["agent"].as_str().unwrap())
                    .trim()
                    .to_owned()
            })
            .collect();
        agents.join(", ")
    };
    assert_eq!(runs(&[]), "claude, claude, claude");
    mesa(&live, &["config", "set", "defaultAgent", "codex"], &[]);
    assert_eq!(runs(&[]), "codex, codex, codex");
    let picked = ["--agents", "lead=claude:opus,reviewer=antigravity"];
    assert_eq!(runs(&picked), "claude opus, codex, antigravity");
    let wrong = [&["bots"], &SMALL[..], &["--agents", "painter=codex"]].concat();
    let (_, why) = refused(&live, &wrong, &[]);
    assert!(why.contains("painter=codex"), "{why}");
}

#[test]
fn a_team_in_general_works_on_any_project() {
    let live = with_claude();
    let args = [
        "team", "create", "Any crew", "--kind", "dev", "--budget", "0",
    ];
    done(&live, &args);
    for name in ["lead", "developer", "reviewer", "tester", "designer"] {
        let bot = done(&live, &["show", name]);
        let project = bot["project"].as_str().unwrap_or_default();
        assert!(project.is_empty() && bot["onlyProjects"] != true, "{bot}");
    }
}

#[test]
fn a_team_is_made_whole_or_not_at_all() {
    let live = with_claude();
    // No forge: the tester has nothing to try, and no other bot is made without it.
    let whole = [
        "team",
        "create",
        "Tide team",
        "--project",
        "lantern-cove",
        "--budget",
        "30",
        "--dry-run",
    ];
    let dry = done(&live, &whole);
    let tester = &dry["members"][3];
    assert!(
        tester["role"] == "tester" && tester["problem"].is_string(),
        "{tester}"
    );
    let (_, why) = refused(
        &live,
        &[
            "bots",
            "team",
            "create",
            "Tide team",
            "--project",
            "lantern-cove",
            "--budget",
            "30",
        ],
        &[],
    );
    assert!(
        why.contains("the tester: ") && why.contains("needs"),
        "{why}"
    );
    for (flags, says) in [
        (["--without", "lead"], "keeps its lead"),
        (["--names", "developer=scout"], "scout"),
        (
            ["--names", "developer=reef,reviewer=reef"],
            "two bots cannot both be reef",
        ),
    ] {
        let args = [&["bots"], &SMALL[..], &flags[..]].concat();
        let (_, why) = refused(&live, &args, &[]);
        assert!(why.contains(says), "{says}: {why}");
    }
    // The third note cannot be written, once two bots are made.
    let note = live.home.join("vault/bots/reviewer.md");
    std::fs::create_dir_all(&note).unwrap();
    let named = ["--names", "reviewer=reviewer"];
    let args = [&["bots"], &SMALL[..], &named].concat();
    let (_, why) = refused(&live, &args, &[]);
    assert!(why.contains("no bot was made"), "{why}");
    assert_eq!(names(&done(&live, &["list"])), ["scout"]);
    assert_eq!(done(&live, &["groups"])["groups"], json!([]));
    for name in ["lead", "developer"] {
        assert!(
            !live.home.join(format!("vault/bots/{name}.md")).exists(),
            "{name}"
        );
    }
}

#[test]
fn work_goes_round_three_times_and_then_the_lead_has_it() {
    let live = with_claude();
    done(&live, &SMALL);
    let split = done(&live, &["show", "lead"]);
    assert_eq!(split["budgetUsdPerWeek"], 10);
    let item = done(
        &live,
        &[
            "items",
            "add",
            "lead",
            "Show the tide chart in metres",
            "--done",
            "Every height is in metres",
        ],
    );
    let n = item["number"].to_string();
    let [lead, developer, reviewer] = ["lead", "developer", "reviewer"].map(|bot| home(&live, bot));
    let hand = |to| ["bots", "items", "hand", n.as_str(), "--to", to];
    let run = |to, from: &str| mesa(&live, &hand(to), &inside(from));
    run("developer", &lead);
    for _ in 0..2 {
        run("reviewer", &developer);
        run("developer", &reviewer);
    }
    run("reviewer", &developer);
    let (_, why) = refused(&live, &hand("developer"), &inside(&reviewer));
    assert!(why.contains("lead brings it to the person"), "{why}");
    run("lead", &reviewer);
    let note = ["--person", "--note", "Still open"];
    mesa(&live, &[&hand("")[..4], &note].concat(), &inside(&lead));

    // Nobody in a team merges, for as long as it is in one.
    let merge = || {
        let merge = ["prs", "merge", "lantern-cove", "7"];
        refused(&live, &merge, &inside(&developer)).1
    };
    assert!(merge().contains("only the person merges"), "{}", merge());
    let left = ["groups", "set", "Tide team", "members", "lead,reviewer"];
    done(&live, &left);
    assert!(!merge().contains("only the person merges"), "{}", merge());
}

#[test]
fn a_team_goes_in_one_step_and_its_notes_stay() {
    let live = with_claude();
    done(&live, &SMALL);
    done(&live, &["chat", "developer"]);
    let (_, why) = refused(&live, &["bots", "team", "remove", "Tide team"], &[]);
    assert!(why.contains("sessions that have not ended"), "{why}");
    assert_eq!(names(&done(&live, &["list"])).len(), 4);
    // A bot of the person's own that joined stays.
    set(&live, &["model", "haiku"]);
    done(
        &live,
        &[
            "groups",
            "set",
            "Tide team",
            "members",
            "lead,developer,reviewer,scout",
        ],
    );
    let gone = done(&live, &["team", "remove", "Tide team", "--stop"]);
    assert_eq!(gone["bots"], json!(["lead", "developer", "reviewer"]));
    assert_eq!(names(&done(&live, &["list"])), ["scout"]);
    assert_eq!(done(&live, &["groups"])["groups"], json!([]));
    assert!(live.home.join("vault/bots/lead.md").exists());
    // The next team does not take over their memory.
    let next = done(&live, &[&SMALL[..], &["--dry-run"]].concat());
    assert_eq!(
        names(&next["members"]),
        ["lead-2", "developer-2", "reviewer-2"]
    );
}

#[test]
fn what_one_bot_of_a_team_spends_counts_against_the_budget_they_share() {
    let live = with_claude();
    // What scout, on the same agent and model, cost is what each of them is expected to.
    live.session("home0001", json!({"bot": "scout"}));
    used(&live, &[row("home0001", &now(), SONNET)]);
    done(&live, &["usage", "scout"]);
    let dry = done(&live, &[&SMALL[..], &["--dry-run"]].concat());
    assert_eq!(
        dry["expectedUsdPerWeek"].as_f64().unwrap().round(),
        6.0,
        "{dry}"
    );

    done(&live, &[&SMALL[..], &["--shared"]].concat());
    done(&live, &["groups", "set", "Tide team", "budget", "1.5"]);
    let add = ["items", "add", "lead", "Metres", "--done", "In metres"];
    let n = done(&live, &add)["number"].to_string();
    let lead = home(&live, "lead");
    let hand = ["bots", "items", "hand", &n, "--to", "reviewer"];
    live.session("home0002", json!({"bot": "developer"}));
    used(&live, &[row("home0002", &now(), SONNET)]);
    let (_, why) = refused(&live, &hand, &inside(&lead));
    assert!(why.contains("weekly budget, or its team has"), "{why}");
    done(&live, &["groups", "set", "Tide team", "budget", "0"]);
    mesa(&live, &hand, &inside(&lead));
}
