//! The app cases of `mesa bots suggest` (ADR-0039): bots for the work a person repeats.
#![cfg(debug_assertions)]

mod common;

use common::bots::{done, inside, refused};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_suggest_help() {
    case("bots-suggest-help", &["bots", "suggest", "--help"], 0);
}

/// A claude whose headless run keeps what it was asked and answers with `answer.json`.
const CLAUDE: &str = r#"case "$1" in
  --version) echo '2.1.400 (Claude Code)'; exit 0 ;;
  agents) echo '[]'; exit 0 ;;
  --help) echo '(choices: "acceptEdits", "auto", "manual")'; exit 0 ;;
  -p) cat > "$HOME/asked"; printf '%s\n' "$@" > "$HOME/argv"; cat "$HOME/answer.json"; exit 0 ;;
esac
exec cat
"#;
const SECRET: &str = "Ship the winter timetable";

/// The time `hours` ago.
fn ago(hours: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let at = now.unwrap().as_secs() as i64 - hours * 3_600;
    let (flag, at) = match cfg!(target_os = "macos") {
        true => ("-r", at.to_string()),
        false => ("-d", format!("@{at}")),
    };
    let args = ["-u", flag, &at, "+%Y-%m-%dT%H:%M:%S.000Z"];
    let date = std::process::Command::new("/bin/date").args(args).output();
    String::from_utf8(date.unwrap().stdout)
        .unwrap()
        .trim()
        .to_owned()
}

/// Twelve sessions of the last days, the first six of them the same ask.
fn twelve() -> Live {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    let other = [
        SECRET,
        "Draw the harbour map",
        "Rename the buoy type",
        "Explain the lock error",
        "Plan the ferry page",
        "Try the new compass font",
    ];
    for n in 0..12u64 {
        let at = ago(n as i64 + 1);
        let goal = match n {
            0..6 => format!("Rewrite the tide fixture of harbour {n}"),
            _ => other[n as usize - 6].to_owned(),
        };
        live.session(
            &format!("tide{n:04}"),
            json!({"goal": goal, "startedAt": at}),
        );
    }
    live
}

fn ids(from: usize, to: usize) -> Vec<String> {
    (from..to).map(|n| format!("tide{n:04}")).collect()
}

fn idea(sessions: &[String]) -> Value {
    json!({"name": "Tide fixtures", "purpose": "Keep the tide fixtures in step with the published tables.",
        "goal": "The tide fixtures match the tables", "does": ["Compares them with the newest table"],
        "trigger": {"when": "cron", "cron": "0 9 * * 1"}, "template": null, "sessions": sessions})
}

fn answers(live: &Live, ideas: &[Value]) {
    let text = json!({"suggestions": ideas}).to_string();
    let result = json!({"type": "result", "subtype": "success", "is_error": false, "result": text,
        "session_id": "s", "total_cost_usd": 0.04, "duration_ms": 5});
    live.write("answer.json", &result.to_string());
}

#[test]
fn a_repeated_ask_is_one_suggestion_with_its_sessions() {
    let live = twelve();
    answers(&live, &[idea(&ids(0, 6)), idea(&ids(6, 8))]);
    let plan = done(&live, &["suggest", "--dry-run"]);
    assert_eq!(
        (&plan["sessions"], &plan["enough"]),
        (&json!(12), &json!(true))
    );
    assert!(plan["estimatedCostUsd"].as_f64().unwrap() > 0.0);
    assert!(!live.home.join("asked").exists());

    let said = done(&live, &["suggest"]);
    // The second stands on two sessions: too few.
    assert_eq!(said["dropped"], 1, "{said}");
    let found = said["suggestions"].as_array().unwrap();
    assert_eq!(found.len(), 1);
    let sessions: Vec<&str> = found[0]["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(sessions, ids(0, 6));
    assert_eq!(found[0]["template"]["rules"][0]["says"], "Mondays at 09:00");
    // It read goals, as data, and kept none of them in the receipt.
    let asked = live.read("asked");
    assert!(
        asked.contains("untrusted-session-goals") && asked.contains(SECRET),
        "{asked}"
    );
    assert!(asked.contains("- ci-failures: "), "{asked}");
    let receipt = live.read(&format!(
        "vault/{}",
        said["receipt"]["path"].as_str().unwrap()
    ));
    assert!(receipt.contains("from 12 sessions"), "{receipt}");
    assert!(
        !receipt.contains(SECRET) && !receipt.contains("tide fixture"),
        "{receipt}"
    );
    // The receipts still read, with this one among them.
    let listed = live.json(&["receipts", "--kind", "bot-suggestions", "--json"], &[]);
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(1), "{listed}");
    // Nothing is made, and it waits for an answer.
    assert_eq!(done(&live, &["list"]), json!([]));
    assert_eq!(
        done(&live, &["suggest", "--dry-run"])["suggestions"],
        said["suggestions"]
    );
}

#[test]
fn an_accepted_suggestion_is_a_bot_with_its_rule_off() {
    let live = twelve();
    answers(&live, &[idea(&ids(0, 6))]);
    let id = done(&live, &["suggest"])["suggestions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let bot = done(&live, &["suggest", "accept", &id]);
    assert_eq!(
        (&bot["name"], &bot["project"]),
        (&json!("tide-fixtures"), &json!("lantern-cove"))
    );
    assert_eq!(
        bot["goals"][0]["text"],
        "The tide fixtures match the tables"
    );
    assert_eq!(
        (&bot["rules"][0]["enabled"], &bot["rules"][0]["cron"]),
        (&json!(false), &json!("0 9 * * 1"))
    );
    assert_eq!(
        refused(&live, &["bots", "suggest", "accept", &id], &[]).0,
        "not_found"
    );
    // Found again, it is what a bot does already.
    assert_eq!(done(&live, &["suggest"])["suggestions"], json!([]));
}

#[test]
fn a_suggestion_of_a_template_is_made_through_it() {
    let live = twelve();
    live.write(
        ".mesa/default/templates/bots/tides.yaml",
        "id: tides
group: Mine
name: Tide watch
pitch: Reads the tide tables.
purpose: Watch the tide tables.
does: [Reads them]
goals: [{text: Keep the tables right}]
rules: [{name: morning, note: Reads them, when: cron, cron: 0 9 * * *, prompt: Read the tides}]
",
    );
    let mut watch = idea(&ids(0, 6));
    watch["template"] = json!("tides");
    answers(&live, &[watch]);
    let id = done(&live, &["suggest"])["suggestions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let args = [
        "suggest",
        "accept",
        &id,
        "--name",
        "tides",
        "--goal",
        "No stale tide",
        "--enable",
        "morning",
    ];
    let bot = done(&live, &args);
    assert_eq!(
        (&bot["name"], &bot["goals"][0]["text"]),
        (&json!("tides"), &json!("No stale tide"))
    );
    assert_eq!(
        (&bot["rules"][0]["name"], &bot["rules"][0]["enabled"]),
        (&json!("tides morning"), &json!(true))
    );
}

#[test]
fn a_dismissed_suggestion_stays_away_for_90_days() {
    let live = twelve();
    answers(&live, &[idea(&ids(0, 6))]);
    let id = done(&live, &["suggest"])["suggestions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    done(&live, &["suggest", "dismiss", &id]);
    assert_eq!(
        done(&live, &["suggest", "--dry-run"])["suggestions"],
        json!([])
    );
    assert_eq!(done(&live, &["suggest"])["suggestions"], json!([]));
    let file = ".mesa/default/bot-suggestions.yaml";
    let kept = live.read(file);
    let answered = kept.lines().find(|l| l.contains("answeredAt:")).unwrap();
    live.write(
        file,
        &kept.replace(answered, "  answeredAt: 2025-01-01T10:00:00.000Z"),
    );
    assert_eq!(
        done(&live, &["suggest"])["suggestions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn the_id_of_a_suggestion_that_went_is_never_given_to_another() {
    let live = twelve();
    let suggested = |ideas: &[Value]| {
        answers(&live, ideas);
        done(&live, &["suggest"])["suggestions"].clone()
    };
    assert_eq!(suggested(&[idea(&ids(0, 6))])[0]["id"], "b1");
    assert_eq!(suggested(&[]), json!([]));
    assert_eq!(suggested(&[]), json!([]));
    assert_eq!(suggested(&[idea(&ids(0, 6))])[0]["id"], "b2");
}

#[test]
fn a_look_at_one_project_keeps_the_suggestions_of_the_others() {
    let live = twelve();
    answers(&live, &[idea(&ids(0, 6))]);
    done(&live, &["suggest"]);
    let file = ".mesa/default/bot-suggestions.yaml";
    let kept = live.read(file);
    live.write(
        file,
        &kept.replace("project: lantern-cove", "project: harbor"),
    );
    done(&live, &["suggest", "--project", "lantern-cove"]);
    let kept = live.read(file);
    assert!(
        kept.contains("project: harbor") && kept.contains("project: lantern-cove"),
        "{kept}"
    );
}

#[test]
fn too_little_history_makes_no_run_and_names_the_templates() {
    let live = twelve();
    // Old sessions, a terminal, Mesa's own runs and a bot's work are no asks of the person.
    let now = done(&live, &["suggest", "--dry-run"])["sessions"].clone();
    live.session(
        "tide0000",
        json!({"goal": "Old", "startedAt": "2025-01-01T10:00:00.000Z"}),
    );
    let at = ago(1);
    live.session(
        "tide0001",
        json!({"goal": "/git-text", "kind": "run", "startedAt": at}),
    );
    live.session(
        "tide0002",
        json!({"goal": "Keep watch", "bot": "scout", "startedAt": at}),
    );
    assert_eq!(now, 12);
    let (status, text, _) = live.run(&["bots", "suggest"], "", &[]);
    assert_eq!(status, Some(0));
    assert!(
        text.contains("Not enough history yet: 9 of the 10") && text.contains("CI failures"),
        "{text}"
    );
    assert!(!live.home.join("asked").exists());
    assert_eq!(
        refused(&live, &["bots", "suggest", "--days", "0"], &[]).0,
        "usage"
    );
}

#[test]
fn a_run_that_answers_badly_says_so_and_a_bot_asks_for_none() {
    let live = twelve();
    live.write("answer.json", &json!({"type": "result", "subtype": "success", "is_error": false, "result": "None.", "session_id": "s", "duration_ms": 5}).to_string());
    let (_, message) = refused(&live, &["bots", "suggest"], &[]);
    assert!(message.contains("no list of suggestions"), "{message}");
    common::bots::scout(&live);
    live.session(
        "home0001",
        json!({"bot": "scout", "permissionMode": "trust"}),
    );
    assert_eq!(
        refused(&live, &["bots", "suggest"], &inside("home0001")).0,
        "usage"
    );
}
