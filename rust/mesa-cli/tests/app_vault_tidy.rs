//! The vault's tidy-up: `mesa vault tidy` lists, `mesa vault archive` moves what a person picked, and
//! `mesa vault restore` puts it back.

use crate::common;

use common::bots::{mesa, refused};
use common::{Live, case};
use serde_json::{Value, json};

const HOURLY: &str = "wiki/decisions/2026-01-01-tide-feed-hourly.md";
const DAILY: &str = "wiki/decisions/2026-01-02-tide-feed-daily.md";
const OLD: &str = "wiki/notes/lantern-oil.md";
const NEW: &str = "wiki/notes/lantern-oil-again.md";
const OIL: &str =
    "The harbour lantern burns whale oil, refilled every second evening by the keeper.\n";

fn at(live: &Live, path: &str) -> std::path::PathBuf {
    let vault = mesa(live, &["vault", "status"], &[])["path"].clone();
    std::path::Path::new(vault.as_str().unwrap()).join(path)
}

/// Puts `text` at `path`, last changed on `day` of January 2026.
fn put(live: &Live, path: &str, day: u64, text: &str) {
    let file = at(live, path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, text).unwrap();
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_767_225_600 + day * 86_400);
    let opened = std::fs::File::options().write(true).open(file).unwrap();
    opened.set_modified(when).unwrap();
}

fn get(live: &Live, path: &str) -> String {
    std::fs::read_to_string(at(live, path)).unwrap()
}

fn is_there(live: &Live, path: &str) -> bool {
    at(live, path).exists()
}

/// A note of Mesa's with `more` frontmatter.
fn note(kind: &str, more: &str, body: &str) -> String {
    format!("---\nsource: mesa\ntype: {kind}\nproject: lantern-cove\n{more}---\n{body}")
}

/// A vault with a replaced decision and a repeated note, each with its index line.
fn untidy() -> Live {
    let live = Live::new();
    let by = format!("superseded_by: \"[[{}]]\"\n", bare(DAILY));
    put(
        &live,
        HOURLY,
        1,
        &note("decision", &by, "# Tide feed hourly\n\nHourly.\n"),
    );
    put(
        &live,
        DAILY,
        2,
        &note("decision", "", "# Tide feed daily\n\nOnce a day.\n"),
    );
    put(
        &live,
        OLD,
        1,
        &note("note", "", &format!("# Lantern oil\n\n{OIL}")),
    );
    put(
        &live,
        NEW,
        2,
        &note("note", "", &format!("# Lantern oil supply\n\n{OIL}")),
    );
    let line = |path: &str, said: &str| format!("- [[{}]]: {said}\n", bare(path));
    let index = [
        "# Index\n\n".to_owned(),
        line(HOURLY, "Tide feed hourly"),
        line(OLD, "Lantern oil, in the keeper's own words"),
        line(NEW, "Lantern oil supply"),
    ];
    put(&live, "index.md", 1, &index.concat());
    live
}

fn bare(path: &str) -> &str {
    path.strip_suffix(".md").unwrap()
}

fn tidy(live: &Live) -> Vec<Value> {
    let found = mesa(live, &["vault", "tidy"], &[]);
    let items = found["items"].as_array().unwrap().clone();
    assert_eq!(found["total"], items.len());
    items
}

/// The candidate at `path` as `mesa vault archive` takes it.
fn pick(live: &Live, path: &str) -> String {
    let found = tidy(live);
    let item = found.iter().find(|i| i["path"] == path);
    let item = item.unwrap_or_else(|| panic!("{path} is no candidate: {found:?}"));
    format!("{path}@{}", item["hash"].as_str().unwrap())
}

/// Every file of the vault with its text.
fn all(live: &Live) -> Vec<(String, Vec<u8>)> {
    let listed = mesa(live, &["vault", "list"], &[]);
    let items = listed["items"].as_array().unwrap().iter();
    let paths = items.map(|i| i["path"].as_str().unwrap().to_owned());
    paths
        .map(|p| (p.clone(), std::fs::read(at(live, &p)).unwrap()))
        .collect()
}

#[test]
fn vault_tidy_help() {
    case("vault-tidy-help", &["vault", "tidy", "--help"], 0);
}

#[test]
fn vault_archive_help() {
    case("vault-archive-help", &["vault", "archive", "--help"], 0);
}

#[test]
fn vault_restore_help() {
    case("vault-restore-help", &["vault", "restore", "--help"], 0);
}

#[test]
fn tidy_lists_what_was_replaced_or_repeated_and_changes_nothing() {
    let live = untidy();
    let before = all(&live);
    let found = tidy(&live);
    let shown: Vec<_> = found
        .iter()
        .map(|i| [&i["path"], &i["reason"], &i["keep"]].map(|v| v.as_str().unwrap()))
        .collect();
    assert_eq!(
        shown,
        [[HOURLY, "superseded", DAILY], [OLD, "duplicate", NEW]]
    );
    assert_eq!(found[0]["project"], "lantern-cove");
    let other = mesa(&live, &["vault", "tidy", "--project", "tern-quarry"], &[]);
    assert_eq!(other["items"], json!([]));
    // A session may look.
    mesa(
        &live,
        &["vault", "tidy"],
        &[("MESA_SESSION_ID", "a1b2c3d4")],
    );
    let (_, said, _) = live.run(&["vault", "tidy"], "", &[]);
    assert!(said.contains(&format!("replaced by {DAILY}")), "{said}");
    assert_eq!(all(&live), before);
}

#[test]
fn what_is_the_persons_or_only_alike_is_no_candidate() {
    let live = Live::new();
    let same = |title: &str| format!("# {title}\n\n{OIL}");
    put(&live, NEW, 9, &note("note", "", &same("Lantern oil")));
    put(
        &live,
        "wiki/notes/locked.md",
        1,
        &note("note", "locked: true\n", &same("Lantern oil")),
    );
    put(
        &live,
        "wiki/notes/hers.md",
        1,
        &format!(
            "---\ntype: note\nproject: lantern-cove\n---\n{}",
            same("Lantern oil")
        ),
    );
    for path in ["raw/oil.md", "receipts/oil.md", "archive/wiki/notes/oil.md"] {
        put(&live, path, 1, &note("note", "", &same("Lantern oil")));
    }
    // Another project, another type, another number, another subject.
    let other = note("note", "", &same("Lantern oil")).replace("lantern-cove", "tern-quarry");
    put(&live, "wiki/notes/quarry.md", 1, &other);
    put(
        &live,
        "wiki/decisions/oil.md",
        1,
        &note("decision", "", &same("Lantern oil")),
    );
    put(
        &live,
        "wiki/notes/two.md",
        1,
        &note("note", "", &same("Lantern oil 2")),
    );
    put(
        &live,
        "wiki/notes/ferry.md",
        1,
        &note("note", "", &same("Ferry timetable")),
    );
    let text =
        "# Lantern oil\n\nPrices doubled since winter; order barrels from another merchant.\n";
    put(&live, "wiki/notes/price.md", 1, &note("note", "", text));
    // Its link would lead nowhere from another folder.
    let tied = same("Lantern oil") + "See [[../decisions/oil]].\n";
    put(&live, "wiki/notes/tied.md", 1, &note("note", "", &tied));
    // A canvas shows it by its path.
    let shown = "wiki/notes/shown.md";
    put(&live, shown, 1, &note("note", "", &same("Lantern oil")));
    assert_eq!(tidy(&live)[0]["path"], shown);
    let canvas = json!({"nodes": [{"id": "a", "type": "file", "file": shown}]});
    put(&live, "board.canvas", 1, &canvas.to_string());
    assert_eq!(tidy(&live), Vec::<Value>::new());
    let (_, said, _) = live.run(&["vault", "tidy"], "", &[]);
    assert_eq!(said, "nothing to tidy up\n");
}

#[test]
fn picked_notes_move_with_their_index_lines_and_come_back() {
    let live = untidy();
    put(
        &live,
        "wiki/notes/guide.md",
        3,
        "See [[wiki/notes/lantern-oil]] and [[lantern-oil]].\n",
    );
    let (index, text) = (get(&live, "index.md"), get(&live, OLD));
    let (hourly, old) = (pick(&live, HOURLY), pick(&live, OLD));
    let receipts = || mesa(&live, &["receipts"], &[]).as_array().unwrap().len();
    let before = receipts();

    let args = ["vault", "archive", &hourly, &old];
    let done = mesa(&live, &args, &[]);
    let put_away = format!("archive/{OLD}");
    assert_eq!(done["changed"], true);
    assert_eq!(done["notes"][1], json!({"from": OLD, "to": put_away}));
    assert_eq!(receipts(), before + 1);
    let receipt = get(&live, done["receipt"]["path"].as_str().unwrap());
    assert!(
        receipt.contains("Archived 2 vault notes") && receipt.contains(NEW),
        "{receipt}"
    );
    assert!(!is_there(&live, OLD) && get(&live, &put_away) == text);
    assert_eq!(
        get(&live, "index.md"),
        format!("# Index\n\n- [[{}]]: Lantern oil supply\n", bare(NEW))
    );

    // Links still find it, and nothing of the archive counts as current.
    let read = mesa(&live, &["vault", "read", &put_away], &[]);
    assert_eq!(read["backlinks"], json!(["wiki/notes/guide.md"]));
    let health = mesa(&live, &["vault", "health"], &[]).to_string();
    assert!(
        !health.contains("broken-link") && !health.contains(&put_away),
        "{health}"
    );
    let context = mesa(&live, &["vault", "context", "lantern-cove"], &[]).to_string();
    assert!(
        context.contains(NEW) && !context.contains("archive/"),
        "{context}"
    );
    let away = format!("archive/{HOURLY}");
    assert_eq!(
        mesa(&live, &["vault", "read", &away], &[])["supersededBy"],
        DAILY
    );
    assert_eq!(tidy(&live), Vec::<Value>::new());

    // The same again changes nothing.
    let kept = all(&live);
    let again = mesa(&live, &args, &[]);
    assert_eq!(
        (&again["changed"], &again["receipt"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(all(&live), kept);

    let back = ["vault", "restore", &away, &put_away];
    assert_eq!(mesa(&live, &back, &[])["changed"], true);
    assert!(get(&live, OLD) == text && !is_there(&live, &put_away));
    let sorted = |text: &str| {
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        lines.sort();
        lines
    };
    assert_eq!(sorted(&get(&live, "index.md")), sorted(&index));
    assert_eq!(receipts(), before + 2);
    assert_eq!(mesa(&live, &back, &[])["changed"], false);
}

#[test]
fn a_replaced_decision_stays_replaced_once_the_newer_one_is_archived_too() {
    let live = untidy();
    let by = "superseded_by: \"[[wiki/decisions/2026-01-03-tide-feed-weekly]]\"\n";
    put(
        &live,
        DAILY,
        2,
        &note("decision", by, "# Tide feed daily\n\nOnce a day.\n"),
    );
    let newest = "wiki/decisions/2026-01-03-tide-feed-weekly.md";
    put(
        &live,
        newest,
        3,
        &note("decision", "", "# Tide feed weekly\n\nOnce a week.\n"),
    );
    mesa(&live, &["vault", "archive", &pick(&live, DAILY)], &[]);
    let read = mesa(&live, &["vault", "read", HOURLY], &[]);
    assert_eq!(read["supersededBy"], format!("archive/{DAILY}"));
    let found = mesa(&live, &["vault", "search", "tide", "feed"], &[]);
    assert_eq!(found["items"][0]["path"], newest);
    assert_eq!(found["total"], 1);
}

#[test]
fn a_run_that_stopped_after_a_move_is_finished_by_the_same_run() {
    let live = untidy();
    let (hourly, old) = (pick(&live, HOURLY), pick(&live, OLD));
    let away = format!("archive/{HOURLY}");
    std::fs::create_dir_all(at(&live, &away).parent().unwrap()).unwrap();
    std::fs::rename(at(&live, HOURLY), at(&live, &away)).unwrap();
    let done = mesa(&live, &["vault", "archive", &hourly, &old], &[]);
    assert_eq!(done["changed"], true);
    let receipt = get(&live, done["receipt"]["path"].as_str().unwrap());
    assert!(
        receipt.contains(HOURLY) && receipt.contains(OLD),
        "{receipt}"
    );
    assert!(!get(&live, "index.md").contains("hourly"));
    assert!(is_there(&live, &away) && !is_there(&live, OLD));
}

#[test]
fn a_note_archived_before_keeps_its_index_line_for_the_way_back() {
    let live = untidy();
    let (hourly, old) = (pick(&live, HOURLY), pick(&live, OLD));
    mesa(&live, &["vault", "archive", &hourly], &[]);
    mesa(&live, &["vault", "archive", &hourly, &old], &[]);
    mesa(
        &live,
        &["vault", "restore", &format!("archive/{HOURLY}")],
        &[],
    );
    let line = format!("- [[{}]]: Tide feed hourly\n", bare(HOURLY));
    assert!(get(&live, "index.md").ends_with(&line));
}

#[test]
fn a_name_taken_in_the_archive_or_back_in_the_vault_is_never_written_over() {
    let live = untidy();
    let first = format!("archive/{OLD}");
    put(&live, &first, 1, "An older one.\n");
    let done = mesa(&live, &["vault", "archive", &pick(&live, OLD)], &[]);
    let second = format!("archive/2/{OLD}");
    assert_eq!(done["notes"][0]["to"], second);
    assert_eq!(get(&live, &first), "An older one.\n");
    // Both go back to one place.
    let kept = all(&live);
    let (code, message) = refused(&live, &["vault", "restore", &first, &second], &[]);
    assert_eq!(code, "conflict", "{message}");
    assert_eq!(all(&live), kept);
    mesa(&live, &["vault", "restore", &second], &[]);
    let (code, _) = refused(&live, &["vault", "restore", &first], &[]);
    assert_eq!(code, "conflict");
    assert!(get(&live, OLD).contains(OIL));
}

#[test]
fn what_cannot_be_archived_or_restored_is_refused_and_nothing_moves() {
    let live = untidy();
    let (hourly, old) = (pick(&live, HOURLY), pick(&live, OLD));
    let window = [("MESA_SESSION_ID", "a1b2c3d4")];
    let changed = get(&live, OLD) + "One more line.\n";
    put(&live, OLD, 1, &changed);
    put(&live, "archive/wiki/notes/kept.md", 1, "Kept.\n");
    let kept = all(&live);
    let none = format!("wiki/notes/none.md@{}", "0".repeat(12));
    for (args, env, code, why) in [
        (
            vec!["archive", &hourly, &old],
            &[][..],
            "conflict",
            "changed since",
        ),
        (vec!["archive", OLD], &[], "usage", "<path>@<hash>"),
        (vec!["archive", &none], &[], "not_found", "no note at"),
        (
            vec!["archive", "../out.md@0"],
            &[],
            "usage",
            "outside the vault",
        ),
        (
            vec!["archive", &hourly],
            &window,
            "usage",
            "a person's to do",
        ),
        (
            vec!["restore", "archive/wiki/notes/kept"],
            &window,
            "usage",
            "a person's to do",
        ),
        (vec!["restore", OLD], &[], "usage", "under archive/wiki/"),
        (
            vec!["restore", "archive/wiki/notes/none.md"],
            &[],
            "not_found",
            "no note at",
        ),
    ] {
        let args = [&["vault"], &args[..]].concat();
        let (said, message) = refused(&live, &args, env);
        assert_eq!(said, code, "{message}");
        assert!(message.contains(why), "{message}");
        assert_eq!(all(&live), kept, "{why}");
    }
    let (_, message) = refused(
        &live,
        &["vault", "archive", &hourly],
        &[("MESA_VAULT_READ_ONLY", "1")],
    );
    assert!(message.contains("read-only run"), "{message}");
    // The newer decision went since the list: the older one is all there is.
    std::fs::remove_file(at(&live, DAILY)).unwrap();
    let (_, message) = refused(&live, &["vault", "archive", &hourly], &[]);
    assert!(
        message.contains("not a note mesa vault tidy proposes"),
        "{message}"
    );
    assert!(is_there(&live, HOURLY));
}

#[test]
fn source_changes_flag_dependent_decisions() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let live = Live::new();
    let phase = Arc::new(AtomicUsize::new(0));
    let served = phase.clone();
    let page = common::http::serve(&live, move |_| {
        let n = served.load(Ordering::SeqCst);
        if n == 3 {
            return Some((403, String::new(), vec![]));
        }
        let hours = if n < 2 { 12 } else { 6 };
        let rule = if n == 4 {
            String::new()
        } else {
            format!("<p>Check every {hours} hours.</p>")
        };
        let html = format!(
            "<html><head><title>Gate rules</title></head><body><article>{rule}<p>Marker number {n} is by the pier.</p></article></body></html>"
        );
        Some((200, "Content-Type: text/html\r\n".into(), html.into_bytes()))
    });
    let project = "lantern-cove";
    let env = [("MESA_TEST_BASE_URL", page.as_str())];
    let run = |args: &[&str]| mesa(&live, args, &env);
    phase.store(3, Ordering::SeqCst);
    let log = get(&live, "log.md");
    let (_, message) = refused(
        &live,
        &[
            "open",
            project,
            "--from",
            "https://harbour.example/rules",
            "--no-notes",
        ],
        &env,
    );
    assert!(message.contains("403"), "{message}");
    assert_eq!(get(&live, "log.md"), log);
    phase.store(0, Ordering::SeqCst);
    let imported = run(&[
        "import",
        "--project",
        project,
        "--no-notes",
        "https://harbour.example/rules",
    ]);
    let snapshot = imported["items"][0]["snapshot"].as_str().unwrap();
    let read = |path: &str| run(&["vault", "read", path]);
    let reviews = || run(&["vault", "tidy", "--project", project])["reviews"].clone();
    let body = "# Gate interval\n\nCheck every 12 hours.\n";
    put(&live, HOURLY, 1, &note("decision", "", body));
    for more in ["locked: true\n", "source: person\n"] {
        let text = if more.starts_with("source") {
            note("decision", "", body).replace("source: mesa", more)
        } else {
            note("decision", more, body)
        };
        put(&live, DAILY, 1, &text);
        assert_eq!(
            refused(&live, &["vault", "cite", DAILY, snapshot, "1"], &[]).0,
            "locked"
        );
        assert_eq!(get(&live, DAILY), text);
    }
    put(
        &live,
        DAILY,
        1,
        &note("decision", "", body).replace(project, "tern-quarry"),
    );
    refused(&live, &["vault", "cite", DAILY, snapshot, "1"], &[]);
    let moved = "projects/tern-quarry/other.md";
    put(&live, moved, 1, &note("decision", "", body));
    refused(&live, &["vault", "cite", moved, snapshot, "1"], &[]);
    assert_eq!(get(&live, moved), note("decision", "", body));
    std::fs::remove_file(at(&live, moved)).unwrap();
    let cite = ["vault", "cite", HOURLY, snapshot, "1"];
    refused(&live, &cite, &[("MESA_SESSION_ID", "a1b2c3d4")]);
    let preview = read(snapshot);
    refused(
        &live,
        &[&cite[..], &["--fingerprint", "changed"]].concat(),
        &[],
    );
    let decision = read(HOURLY);
    refused(
        &live,
        &[&cite[..], &["--decision-version", "changed"]].concat(),
        &[],
    );
    let pinned = [
        &cite[..],
        &[
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
            "--decision-version",
            decision["evidence"]["version"].as_str().unwrap(),
        ],
    ]
    .concat();
    assert!(run(&pinned)["receipt"]["path"].is_string());
    let cited = get(&live, HOURLY);
    refused(
        &live,
        &[
            "vault",
            "save",
            "note",
            "--path",
            HOURLY,
            "--project",
            project,
            "--title",
            "New",
            "--text",
            "Different note",
        ],
        &[],
    );
    assert_eq!(get(&live, HOURLY), cited);
    let source = read(HOURLY)["evidence"]["sources"][0].clone();
    assert_eq!(source["passage"], "Check every 12 hours.");
    assert_eq!(source["snapshot"], snapshot);
    assert!(source["revision"].is_string());
    let refresh = ["import", "refresh", "--project", project, "--no-notes"];
    let change = |n| {
        phase.store(n, Ordering::SeqCst);
        run(&refresh)
    };
    assert!(change(1).get("reviews").is_none());
    assert_eq!(reviews(), json!([]));
    let once = change(2);
    let twice = change(2);
    assert_eq!(once["reviews"].as_array().unwrap().len(), 1);
    assert_eq!(twice["reviews"][0]["id"], once["reviews"][0]["id"]);
    let stale = once["reviews"][0]["preview"].as_str().unwrap();
    refused(&live, &["vault", "review", stale, "confirm"], &[]);
    let before = all(&live);
    let changed = reviews();
    assert_eq!(changed, twice["reviews"]);
    assert_eq!(
        changed,
        run(&["vault", "tidy", "--project", project, "--reviews-only"])["reviews"]
    );
    assert_eq!(all(&live), before);
    assert_eq!(changed.as_array().unwrap().len(), 1);
    assert_eq!(changed[0]["reason"], "changed");
    assert_eq!(changed[0]["before"], source);
    assert_eq!(changed[0]["after"]["passage"], "Check every 6 hours.");
    assert_eq!(
        run(&["vault", "tidy", "--project", "tern-quarry"])["reviews"],
        json!([])
    );
    let id = changed[0]["id"].as_str().unwrap();
    let latest = changed[0]["after"]["snapshot"].as_str().unwrap();
    let original = get(&live, latest);
    std::fs::remove_file(at(&live, latest)).unwrap();
    assert_eq!(reviews()[0]["reason"], "unknown");
    let rechecked = run(&[&refresh[..], &["--changed-only"]].concat());
    assert_eq!(rechecked["skipped"].as_array().unwrap().len(), 1);
    assert_eq!(reviews()[0]["reason"], "changed");
    put(&live, latest, 1, &original);
    let fresh = change(2);
    let latest = fresh["reviews"][0]["after"]["snapshot"].as_str().unwrap();
    let original = get(&live, latest);
    put(&live, latest, 1, "---\ndamaged");
    assert_eq!(reviews()[0]["reason"], "unknown");
    put(&live, latest, 1, &original);
    phase.store(3, Ordering::SeqCst);
    refused(&live, &refresh, &env);
    assert_eq!(reviews()[0]["reason"], "unknown");
    refused(&live, &["vault", "review", id, "confirm"], &[]);
    let unavailable = reviews();
    let pin = get(&live, snapshot);
    put(&live, snapshot, 1, "---\ndamaged");
    refused(
        &live,
        &[
            "vault",
            "review",
            unavailable[0]["id"].as_str().unwrap(),
            "confirm",
        ],
        &[],
    );
    put(&live, snapshot, 1, &pin);
    phase.store(2, Ordering::SeqCst);
    let unchanged = run(&[&refresh[..], &["--changed-only"]].concat());
    assert_eq!(unchanged["skipped"].as_array().unwrap().len(), 1);
    assert_eq!(reviews(), fresh["reviews"]);
    assert_eq!(fresh["reviews"][0]["id"], id);
    change(4);
    let missing = reviews();
    assert_eq!(missing[0]["reason"], "missing");
    assert!(missing[0]["after"]["passage"].is_null());
    let dismissed = run(&[
        "vault",
        "review",
        missing[0]["id"].as_str().unwrap(),
        "dismiss",
    ]);
    assert!(get(&live, dismissed["receipt"]["path"].as_str().unwrap()).contains("dismiss"));
    change(4);
    assert_eq!(reviews(), json!([]));
    change(2);
    let saved = run(&[
        "vault",
        "save",
        "decision",
        "--project",
        project,
        "--title",
        "Gate interval",
        "--decision",
        "Check every 6 hours.",
        "--rationale",
        "New schedule",
        "--supersedes",
        HOURLY,
        "--review",
        id,
    ]);
    assert_eq!(read(HOURLY)["supersededBy"], saved["path"]);
    assert_eq!(read(HOURLY)["body"], body);
    assert_eq!(read(HOURLY)["evidence"]["sources"][0], source);
    let receipt = get(&live, saved["receipt"]["path"].as_str().unwrap());
    assert!(receipt.contains(id) && receipt.contains("afterParagraph"));
    assert_eq!(reviews(), json!([]));
    let search = run(&["vault", "search", "interval", "--project", project]);
    assert_eq!(search["total"], 1);
    assert_eq!(search["items"][0]["path"], saved["path"]);
}

#[test]
fn conflicting_sources_need_an_explicit_choice() {
    let live = Live::new();
    let run = |args: &[&str]| mesa(&live, args, &[]);
    let reviews = || run(&["vault", "tidy"])["reviews"].clone();
    let cite = |path: &str, id: &str, hours: u8| {
        let raw = format!("raw/web/{id}/2026-01-01T1200.md");
        let text = format!(
            "Check after {hours} hours and stop after {} hours.",
            18 - hours
        );
        put(
            &live,
            &raw,
            1,
            &format!(
                "---\nsource: web\nproject: lantern-cove\nid: {id}\nurl: https://harbour.example/{id}\nfetched: 2026-01-01T12:00\n---\n# Rule\n\n{text}\n"
            ),
        );
        put(
            &live,
            path,
            1,
            &note("decision", "", &format!("# Gate interval\n\n{text}\n")),
        );
        run(&["vault", "cite", path, &raw, "1"]);
        raw
    };
    let first = cite(HOURLY, "pier", 12);
    put(
        &live,
        "raw/web/pier/2026-01-01T1201.md",
        2,
        &get(&live, &first)
            .replace("12:00", "12:01")
            .replace("example/pier", "example/another")
            .replace("12 hours", "7 hours"),
    );
    assert_eq!(reviews(), json!([]));
    let items = run(&["import", "list", "--project", "lantern-cove"]);
    assert_eq!(items["items"].as_array().unwrap().len(), 2);
    assert!(
        items["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["selector"].is_string())
    );
    refused(
        &live,
        &["import", "refresh", "--project", "lantern-cove", "pier"],
        &[],
    );
    let goal = run(&["import", "goal", "--project", "lantern-cove", &first]);
    let selector = goal["selector"].as_str().unwrap();
    let newer = "raw/web/pier/2026-01-01T1202.md";
    put(
        &live,
        newer,
        3,
        &get(&live, &first).replace("12:00", "12:02"),
    );
    assert_eq!(
        run(&["import", "goal", "--project", "lantern-cove", selector])["selector"],
        selector
    );
    // Identical text under a different heading cannot stand in for the cited occurrence.
    let repeated = "raw/confluence/point/2026-01-01T1200.md";
    let revised = "raw/confluence/point/2026-01-01T1201.md";
    let rule = get(&live, &first)
        .replace("source: web", "source: confluence")
        .replace("pier", "point")
        .replace(
            "Check after 12 hours and stop after 6 hours.",
            "East\n\nCheck every 12 hours.\n\nWest\n\nCheck every 12 hours.",
        );
    put(&live, repeated, 1, &rule.replace("\n", "\r\n"));
    put(
        &live,
        OLD,
        1,
        &note("decision", "", "# East rule\n\nSee the schedule.\n"),
    );
    let attach = ["vault", "cite", OLD, repeated, "2"];
    let receipts = at(&live, "receipts");
    let held = live.home.join("held");
    let block = || {
        std::fs::rename(&receipts, &held).unwrap();
        std::fs::write(&receipts, "occupied").unwrap();
    };
    let unblock = || {
        std::fs::remove_file(&receipts).unwrap();
        std::fs::rename(&held, &receipts).unwrap();
    };
    let before = get(&live, OLD);
    block();
    refused(&live, &attach, &[]);
    unblock();
    assert_eq!(get(&live, OLD), before);
    run(&attach);
    let moved = rule
        .replace("12:00", "12:01")
        .replace("example/point", "example/new-name");
    put(&live, revised, 2, &moved.replacen("12 hours", "6 hours", 1));
    assert_eq!(reviews()[0]["after"]["passage"], "Check every 6 hours.");
    put(
        &live,
        revised,
        2,
        &moved.replace("East\n", "East\n\nNew signs.\n"),
    );
    assert_eq!(reviews(), json!([]));
    let swapped = moved.replace(
        "East\n\nCheck every 12 hours.\n\nWest\n\nCheck every 12 hours.",
        "West\n\nCheck every 12 hours.\n\nEast\n\nCheck every 6 hours.",
    );
    put(&live, revised, 2, &swapped);
    assert_eq!(reviews()[0]["after"]["passage"], "Check every 6 hours.");
    put(
        &live,
        revised,
        2,
        &moved
            .replacen("12 hours", "6 hours", 1)
            .replace("West", "West revised"),
    );
    assert_eq!(reviews()[0]["after"]["passage"], "Check every 6 hours.");
    let repeated_value = moved.replace("12 hours", "6 hours");
    put(&live, revised, 2, &repeated_value);
    assert_eq!(reviews()[0]["after"]["paragraph"], 2);
    let removed = moved.replacen("Check every 12 hours.\n\n", "", 1) + "\nNew signs.\n";
    put(&live, revised, 2, &removed);
    assert_eq!(reviews()[0]["reason"], "missing");
    put(&live, revised, 2, &moved);
    assert_eq!(reviews(), json!([]));
    run(&["vault", "cite", OLD, repeated, "4"]);
    let shortened = moved.replace("West\n\nCheck every 12 hours.", "South");
    put(&live, revised, 2, &shortened);
    assert_eq!(reviews()[0]["before"]["paragraph"], 4);
    assert_eq!(reviews()[0]["reason"], "missing");
    let west = swapped.replace("12 hours", "6 hours").replacen(
        "East\n\nCheck every 6 hours.",
        "East\n\nCheck every 12 hours.",
        1,
    );
    put(&live, revised, 2, &west);
    assert_eq!(reviews()[0]["before"]["paragraph"], 4);
    assert_eq!(reviews()[0]["after"]["paragraph"], 2);
    put(&live, revised, 2, &moved);
    let adjacent = rule
        .replace("West\n\n", "")
        .replace("Check every 12 hours.", "TTL: 10 s");
    let repeated_path = "raw/confluence/point/2026-01-01T1202.md";
    put(&live, repeated_path, 3, &adjacent.replace("12:00", "12:02"));
    let adjacent_note = "wiki/decisions/adjacent.md";
    put(
        &live,
        adjacent_note,
        1,
        &note("decision", "", "# Adjacent rules\n\nBoth sections.\n"),
    );
    for n in ["2", "3"] {
        run(&["vault", "cite", adjacent_note, repeated_path, n]);
    }
    let latest = "raw/confluence/point/2026-01-01T1203.md";
    put(
        &live,
        latest,
        4,
        &adjacent
            .replace("12:00", "12:03")
            .replace("East", "Intro\n\nEast")
            .replacen("TTL: 10 s", "TTL: 20 s", 1)
            .replace("TTL: 10 s", "TTL: 10 s\n\nNew signs."),
    );
    let changed: Vec<_> = reviews()
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["path"] == adjacent_note)
        .cloned()
        .collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0]["before"]["paragraph"], 2);
    assert_eq!(changed[0]["after"]["paragraph"], 3);
    put(
        &live,
        latest,
        5,
        &adjacent
            .replace("12:00", "12:03")
            .replacen("TTL: 10 s\n\n", "", 1),
    );
    let deleted = reviews();
    let mut lost = deleted
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["path"] == adjacent_note);
    assert_eq!(lost.next().unwrap()["reason"], "missing");
    assert!(lost.next().is_none());
    std::fs::remove_file(at(&live, adjacent_note)).unwrap();
    std::fs::remove_file(at(&live, latest)).unwrap();
    std::fs::remove_file(at(&live, repeated_path)).unwrap();
    let limits = "wiki/decisions/limit.md";
    let east = rule.replace("12:00", "12:02").replace(
        "Check every 12 hours.\n\nWest\n\nCheck every 12 hours.",
        "Limit 12\n\nWest\n\nLimit 6",
    );
    put(&live, repeated_path, 3, &east);
    put(
        &live,
        limits,
        1,
        &note("decision", "", "# Limit\n\nCheck East.\n"),
    );
    run(&["vault", "cite", limits, repeated_path, "2"]);
    put(
        &live,
        latest,
        4,
        &east
            .replace("12:02", "12:03")
            .replace("Limit 12", "Limit 8")
            .replace("Limit 6", "Limit 12"),
    );
    let edited = reviews();
    let limit = edited
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["path"] == limits)
        .unwrap();
    assert_eq!(limit["after"]["passage"], "Limit 8");
    run(&["vault", "cite", limits, repeated_path, "4"]);
    put(
        &live,
        latest,
        4,
        &east
            .replace("12:02", "12:03")
            .replace("Limit 6", "Limit 8")
            .replace("Limit 12", "Limit 6"),
    );
    assert!(
        reviews()
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["path"] == limits
                && r["before"]["paragraph"] == 4
                && r["after"]["passage"] == "Limit 8")
    );
    let swapped = east
        .replace("12:02", "12:03")
        .replace("Limit 12", "Limit X")
        .replace("Limit 6", "Limit 12")
        .replace("Limit X", "Limit 6");
    put(&live, latest, 4, &swapped);
    let swap = reviews();
    let limits_changed = swap
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["path"] == limits && r["reason"] == "changed")
        .count();
    assert_eq!(limits_changed, 2);
    let binary = |text: &str| text.replace("Limit 12", "Allow").replace("Limit 6", "Deny");
    std::fs::remove_file(at(&live, limits)).unwrap();
    put(
        &live,
        limits,
        1,
        &note("decision", "", "# Limits\n\nEast.\n"),
    );
    put(&live, repeated_path, 3, &binary(&east));
    run(&["vault", "cite", limits, repeated_path, "2"]);
    put(&live, latest, 4, &binary(&swapped));
    assert!(
        reviews()
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["path"] == limits && r["after"]["passage"] == "Deny")
    );
    for path in [limits, latest, repeated_path] {
        std::fs::remove_file(at(&live, path)).unwrap();
    }
    let second = cite(DAILY, "dock", 6);
    let pair = reviews();
    assert_eq!(pair.as_array().unwrap().len(), 1);
    assert_eq!(pair[0]["reason"], "contradiction");
    assert_eq!(pair[0]["before"]["snapshot"], first);
    assert_eq!(pair[0]["after"]["snapshot"], second);
    let id = pair[0]["id"].as_str().unwrap();
    let before = get(&live, HOURLY);
    let locked = before.replace("source: mesa", "source: mesa\nlocked: true");
    put(&live, HOURLY, 1, &locked);
    refused(
        &live,
        &["vault", "review", id, "supersede", "--by", DAILY],
        &[],
    );
    assert_eq!(get(&live, HOURLY), locked);
    put(&live, HOURLY, 1, &before);
    let kept = run(&["vault", "review", id, "confirm"]);
    assert!(kept["receipt"]["path"].is_string());
    assert_eq!(kept["beforeParagraph"], 1);
    assert_eq!(kept["afterParagraph"], 1);
    assert_eq!(get(&live, HOURLY), before);
    assert_eq!(reviews(), json!([]));
    let third = cite(NEW, "bay", 4);
    let pairs = reviews();
    let pair = pairs
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["path"] == HOURLY)
        .unwrap();
    let id = pair["id"].as_str().unwrap();
    refused(
        &live,
        &["vault", "review", id, "supersede", "--by", DAILY],
        &[],
    );
    let resolve = ["vault", "review", id, "supersede", "--by", NEW];
    let winner = get(&live, NEW);
    block();
    refused(&live, &resolve, &[]);
    unblock();
    assert_eq!(get(&live, HOURLY), before);
    assert_eq!(get(&live, NEW), winner);
    run(&resolve);
    assert_eq!(run(&["vault", "read", HOURLY])["supersededBy"], NEW);
    assert!(get(&live, NEW).contains("supersedes"));
    std::fs::remove_file(at(&live, &third)).unwrap();
    let unknown = reviews();
    assert_eq!(unknown.as_array().unwrap().len(), 1);
    assert_eq!(unknown[0]["reason"], "unknown");
    assert_eq!(unknown[0]["before"]["snapshot"], third);
    assert_eq!(unknown[0]["before"]["paragraph"], 1);
}
