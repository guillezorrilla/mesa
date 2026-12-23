//! The vault's tidy-up: `mesa vault tidy` lists, `mesa vault archive` moves what a person picked, and
//! `mesa vault restore` puts it back.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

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
