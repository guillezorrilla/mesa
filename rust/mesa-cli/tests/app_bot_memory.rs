//! The app cases of `mesa bots memory` (ADR-0039): a bot's memory read, fixed, undone and tidied.

use crate::common;

use common::bots::{
    SONNET, done, inside, mesa, record, refused, row, scheduled, scout, set, tick, used,
};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_memory_help() {
    case("bots-memory-help", &["bots", "memory", "--help"], 0);
}

/// A claude whose headless run keeps what it was asked, does what `during` says, and answers with
/// `answer.json`.
const CLAUDE: &str = r#"case "$1" in
  --version) echo '2.1.400 (Claude Code)'; exit 0 ;;
  agents) echo '[]'; exit 0 ;;
  --help) echo '(choices: "acceptEdits", "auto", "manual")'; exit 0 ;;
  -p) cat > "$HOME/asked"; printf '%s\n' "$@" > "$HOME/argv"
    echo "$MESA_SESSION_ID" >> "$HOME/ran"
    [ -f "$HOME/during" ] && . "$HOME/during"
    cat "$HOME/answer.json"; exit 0 ;;
esac
exec cat
"#;
const NOTE: &str = "vault/bots/scout.md";
const ARCHIVE: &str = "vault/bots/scout/memory-archive.md";
const LINES: [&str; 5] = [
    "- 2026-01-01: heights are in feet",
    "- 2026-01-02: the ferry leaves at 9\n  only on weekdays",
    "- 2026-01-03: heights are in metres",
    "- 2026-01-04: the 9 ferry leaves from pier 2",
    "- Ask me before a release",
];

/// The bot `scout` with the five lines of `LINES`.
fn five() -> Live {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    scout(&live);
    remember(&live, &LINES);
    live
}

fn remember(live: &Live, lines: &[&str]) {
    let note = live.read(NOTE);
    live.write(
        NOTE,
        &format!("{}\n\n{}\n", note.trim_end(), lines.join("\n")),
    );
}

fn answers(live: &Live, answer: &Value) {
    let result = json!({"type": "result", "subtype": "success", "is_error": false,
        "result": answer.to_string(), "session_id": "s", "total_cost_usd": 0.01, "duration_ms": 5});
    live.write("answer.json", &result.to_string());
}

fn tidier() -> Value {
    json!({"keep": [3, 5], "replaced": [{"line": 1, "by": 3}],
        "merge": [{"lines": [2, 4], "text": "The ferry leaves pier 2 at 9 on weekdays."}]})
}

/// The note past its frontmatter, whose `updated` moves.
fn body(live: &Live) -> String {
    live.read(NOTE)
        .splitn(3, "---\n")
        .last()
        .unwrap()
        .to_owned()
}

fn texts(memory: &Value) -> Vec<&str> {
    let lines = memory["lines"].as_array().unwrap();
    lines
        .iter()
        .map(|line| line["text"].as_str().unwrap())
        .collect()
}

#[test]
fn a_line_is_edited_and_removed_and_each_is_undone() {
    let live = five();
    let before = body(&live);
    let memory = done(&live, &["memory", "scout"]);
    assert_eq!(memory["lines"][1]["more"], "  only on weekdays");
    assert_eq!(memory["lines"][4].get("date"), None);
    assert_eq!(
        (&memory["leftOut"], &memory["upkeep"]["every"]),
        (&json!(0), &json!("off"))
    );

    let edited = done(
        &live,
        &["memory", "edit", "scout", "2", "the ferry leaves at 10"],
    );
    assert_eq!(
        edited["lines"][1]["line"],
        "2026-01-02: the ferry leaves at 10\n  only on weekdays"
    );
    // Read before that edit, the line is another now.
    let stale = [
        "bots",
        "forget",
        "scout",
        "2",
        "--was",
        "2026-01-02: the ferry leaves at 9\n  only on weekdays",
    ];
    assert!(refused(&live, &stale, &[]).1.contains("changed meanwhile"));
    let forgot = done(
        &live,
        &[
            "forget",
            "scout",
            "1",
            "--was",
            "2026-01-01: heights are in feet",
        ],
    );
    assert_eq!(forgot["change"], "m2");
    done(&live, &["remember", "scout", "the harbour closes at dusk"]);

    let memory = done(&live, &["memory", "scout"]);
    let how = |n: usize| memory["changes"][n]["how"].clone();
    assert_eq!([how(0), how(1), how(2)], ["added", "removed", "edited"]);
    // The newest first, then one by its id.
    done(&live, &["memory", "undo", "scout"]);
    done(&live, &["memory", "undo", "scout", "m2"]);
    done(&live, &["memory", "undo", "scout", "m1"]);
    assert_eq!(body(&live), before);
    assert!(
        refused(&live, &["bots", "memory", "undo", "scout"], &[])
            .1
            .contains("nothing to undo")
    );
}

#[test]
fn the_lines_that_no_longer_fit_the_brief_are_marked() {
    let live = Live::new();
    scout(&live);
    let lines: Vec<String> = (10..60)
        .map(|n| format!("- 2026-01-01: fact {n} {}", "x".repeat(200)))
        .collect();
    remember(&live, &lines.iter().map(String::as_str).collect::<Vec<_>>());
    let memory = done(&live, &["memory", "scout"]);
    let out = memory["leftOut"].as_u64().unwrap() as usize;
    assert!(out > 0 && out < 50, "{out}");
    assert_eq!(memory["lines"][out - 1]["fits"], false);
    assert_eq!(memory["lines"][out]["fits"], true);
}

#[test]
fn a_tidy_up_archives_what_it_takes_and_one_undo_brings_it_back() {
    let live = five();
    let before = body(&live);
    answers(&live, &tidier());
    let tidied = done(&live, &["memory", "tidy", "scout"]);
    assert_eq!(
        texts(&tidied),
        [
            "heights are in metres",
            "The ferry leaves pier 2 at 9 on weekdays.",
            "Ask me before a release"
        ]
    );
    assert_eq!(
        tidied["changes"][0]["summary"],
        json!({"learned": 5, "replaced": 1, "merged": 2, "moved": 0})
    );
    let archive = live.read(ARCHIVE);
    for line in &LINES[..2] {
        assert!(archive.contains(line), "{archive}");
    }
    assert_eq!(tidied["archived"].as_array().unwrap().len(), 3);

    // The agent has no tool, and its run is the bot's.
    assert!(
        live.read("argv").contains("--tools\n\n"),
        "{}",
        live.read("argv")
    );
    let asked = live.read("asked");
    assert!(
        asked.contains("```memory\n1. 2026-01-01") && asked.contains("5 (keep). Ask me"),
        "{asked}"
    );
    let run = live.read("ran").trim().to_owned();
    assert_eq!(record(&live, &run)["bot"], "scout");
    used(&live, &[row(&run, &common::now(), SONNET)]);
    assert!(done(&live, &["usage", "scout"])["estimatedCostUsd"].as_f64() > Some(0.0));
    assert_eq!(done(&live, &["show", "scout"])["home"], Value::Null);

    // Nothing is new since, so nothing runs.
    let again = done(&live, &["memory", "tidy", "scout"]);
    assert_eq!(again["upkeep"]["last"]["reason"], "unchanged");

    let undone = done(&live, &["memory", "undo", "scout"]);
    assert_eq!(body(&live), before);
    assert_eq!(undone["archived"], json!([]));
    // What was brought back is left alone when something new has it tidied again.
    done(&live, &["remember", "scout", "the harbour closes at dusk"]);
    answers(&live, &json!({"keep": [1, 2, 3, 4, 5, 6]}));
    let kept = done(&live, &["memory", "tidy", "scout"]);
    assert_eq!(kept["upkeep"]["last"]["outcome"], "nothing");
    let asked = live.read("asked");
    assert!(
        asked.contains("2 (keep). 2026") && asked.contains("\n3. 2026"),
        "{asked}"
    );
}

#[test]
fn a_reply_that_loses_a_line_changes_nothing() {
    let live = five();
    let before = body(&live);
    answers(&live, &json!({"keep": [1, 2, 3, 5]}));
    let (_, why) = refused(&live, &["bots", "memory", "tidy", "scout"], &[]);
    assert!(why.contains("where line 4 went"), "{why}");
    assert_eq!(body(&live), before);
    assert!(!live.home.join(ARCHIVE).exists());
    assert_eq!(
        done(&live, &["memory", "scout"])["upkeep"]["last"]["outcome"],
        "failed"
    );
}

#[test]
fn a_note_that_cannot_be_changed_costs_no_run_and_loses_no_line() {
    let live = five();
    answers(&live, &tidier());
    let before = live.read(NOTE);
    live.write(
        NOTE,
        &before.replace("source: mesa", "source: mesa\nlocked: true"),
    );
    refused(&live, &["bots", "memory", "tidy", "scout"], &[]);
    assert!(!live.home.join("ran").exists());
    let last = || done(&live, &["memory", "scout"])["upkeep"]["last"]["outcome"].clone();
    assert_eq!(last(), "failed");

    live.write(NOTE, &before);
    done(&live, &["memory", "tidy", "scout"]);
    let archived = || done(&live, &["memory", "scout"])["archived"].clone();
    let had = archived();
    assert!(!had.as_array().unwrap().is_empty());
    let folder = live.home.join("vault/bots");
    let allow = |mode| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    allow(0o555);
    let (code, _) = refused(&live, &["bots", "memory", "undo", "scout"], &[]);
    allow(0o755);
    assert_ne!(code, "");
    assert_eq!(archived(), had);
    done(&live, &["memory", "undo", "scout"]);
    assert_eq!(archived(), json!([]));
}

#[test]
fn what_the_person_writes_while_it_runs_wins() {
    let live = five();
    answers(&live, &tidier());
    live.write(
        "during",
        &format!("sed -i.bak 's/heights are in metres/heights are in fathoms/' \"$HOME/{NOTE}\"\n"),
    );
    let tidied = done(&live, &["memory", "tidy", "scout"]);
    assert_eq!(
        texts(&tidied),
        [
            "heights are in feet",
            "heights are in fathoms",
            "The ferry leaves pier 2 at 9 on weekdays.",
            "Ask me before a release"
        ]
    );
}

#[test]
fn upkeep_is_off_until_it_is_turned_on_and_runs_when_due() {
    let live = five();
    answers(&live, &tidier());
    scheduled(&live);
    tick(&live);
    assert!(!live.home.join("ran").exists());

    done(&live, &["memory", "upkeep", "scout", "nightly"]);
    tick(&live);
    assert!(
        !live.home.join("ran").exists(),
        "its first night has not come"
    );
    due(&live);
    tick(&live);
    assert_eq!(
        done(&live, &["memory", "scout"])["upkeep"]["last"]["outcome"],
        "tidied"
    );
    tick(&live);
    assert_eq!(live.read("ran").lines().count(), 1);
}

/// The last turn of every upkeep long ago.
fn due(live: &Live) {
    let file = ".mesa/default/bot-memory.yaml";
    let log = live.read(file);
    let at = log
        .lines()
        .find(|l| l.trim_start().starts_with("since:"))
        .unwrap();
    live.write(file, &log.replace(at, "  since: 2026-01-01T10:00:00.000Z"));
}

#[test]
fn a_paused_bot_and_one_past_its_budget_are_skipped() {
    let live = five();
    answers(&live, &tidier());
    let reason = || done(&live, &["memory", "tidy", "scout"])["upkeep"]["last"]["reason"].clone();
    done(&live, &["pause", "scout"]);
    assert_eq!(reason(), "paused");
    done(&live, &["resume", "scout"]);
    set(&live, &["budgetUsdPerWeek", "1"]);
    live.session(
        "home0001",
        json!({"bot": "scout", "endedAt": common::now()}),
    );
    used(&live, &[row("home0001", &common::now(), SONNET)]);
    assert_eq!(reason(), "budget");
    assert!(!live.home.join("ran").exists());
}

#[test]
fn a_bot_fixes_its_own_lines_and_leaves_upkeep_to_the_person() {
    let live = five();
    live.session("home0001", json!({"bot": "scout"}));
    let own = inside("home0001");
    mesa(
        &live,
        &[
            "bots",
            "memory",
            "edit",
            "scout",
            "1",
            "heights are in yards",
        ],
        &own,
    );
    assert_eq!(done(&live, &["memory", "scout"])["changes"][0]["by"], "bot");
    for args in [
        &["bots", "memory", "tidy", "scout"][..],
        &["bots", "memory", "upkeep", "scout", "nightly"],
        &["bots", "memory", "undo", "scout"],
    ] {
        assert!(refused(&live, args, &own).1.contains("is the person's"));
    }
}
