use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::*;
use crate::usage::ledger::{add, refresh, remove};

struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        let id = crate::shared::state::uuid().unwrap();
        let dir = std::env::temp_dir().join(format!("mesa-usage-{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join("usage.json")
    }

    /// Every file of the ledger with its text.
    fn all(&self) -> BTreeMap<String, String> {
        let mut all = BTreeMap::new();
        for dir in [self.0.clone(), self.0.join("usage")] {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if entry.path().is_file() {
                    let path = entry.path();
                    let name = path.strip_prefix(&self.0).unwrap();
                    let text = std::fs::read_to_string(&path).unwrap();
                    all.insert(name.display().to_string(), text);
                }
            }
        }
        all
    }

    fn put(&self, files: &BTreeMap<String, String>) {
        std::fs::remove_dir_all(&self.0).unwrap();
        std::fs::create_dir_all(self.0.join("usage")).unwrap();
        for (name, text) in files {
            std::fs::write(self.0.join(name), text).unwrap();
        }
    }

    fn ledger(&self) -> Ledger {
        read(&self.file()).unwrap().0
    }

    fn adds(&self, rows: Vec<Row>) -> Ledger {
        let was = read(&self.file()).unwrap();
        add(&self.file(), was, rows, Map::new(), &Map::new()).unwrap()
    }

    /// An older Mesa's file with `rows`, and a stamp of each of their sessions.
    fn older(&self, rows: &[Row]) {
        let of = |stamp: fn(&str) -> Value| -> Map<String, Value> {
            let ids = rows.iter().map(|r| r.session.as_str());
            ids.map(|id| (id.to_owned(), stamp(id))).collect()
        };
        let sources = of(
            |id| json!({"session": id, "nativeSessionId": "n", "file": "f", "size": 1, "mtimeMs": 1, "reader": 5}),
        );
        let hooks = of(|_| json!({"offset": 3, "nativeIds": ["n"], "changedIds": []}));
        let text = json!({"rows": rows, "sources": sources, "hooks": hooks}).to_string();
        std::fs::write(self.file(), text).unwrap();
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn row(id: &str, session: &str, month: &str, input: u64) -> Row {
    serde_json::from_value(json!({"id": id, "session": session, "agent": "claude",
        "nativeSessionId": "n", "at": format!("{month}-03T00:00:00Z"), "source": "claude-transcript",
        "tokens": {"input": input, "output": 1, "cacheRead": 0, "cacheWrite": 0,
            "cacheWrite5m": null, "cacheWrite1h": null},
        "priceVersion": null, "estimatedCostUsd": null, "org": "larkfield", "person": "ines"}))
    .unwrap()
}

fn three() -> Vec<Row> {
    vec![
        row("a", "s1", "2026-01", 1),
        row("b", "s1", "2026-02", 2),
        row("c", "s2", "2026-03", 3),
    ]
}

fn ids(ledger: &Ledger) -> Vec<&str> {
    ledger.rows.iter().map(|r| r.id.as_str()).collect()
}

#[test]
fn a_write_changes_only_the_months_it_has_something_for() {
    let dir = Dir::new();
    dir.adds(three());
    let before = dir.all();
    let names: Vec<&str> = before.keys().map(String::as_str).collect();
    let months = [
        "usage/2026-01.json",
        "usage/2026-02.json",
        "usage/2026-03.json",
    ];
    assert_eq!(names, [&months[..], &["usage/stamps.json"]].concat());
    // What was read again and is as it was writes no month.
    dir.adds(vec![
        row("a", "s1", "2026-01", 1),
        row("d", "s1", "2026-03", 4),
    ]);
    let after = dir.all();
    assert_eq!(after[months[0]], before[months[0]]);
    assert_eq!(after[months[1]], before[months[1]]);
    assert_ne!(after[months[2]], before[months[2]]);
    assert_eq!(ids(&dir.ledger()), ["a", "b", "c", "d"]);
}

#[test]
fn a_row_read_again_replaces_the_one_of_an_earlier_month_and_keeps_whose_it_was() {
    let dir = Dir::new();
    dir.adds(three());
    let mut again = row("a", "s1", "2026-01", 9);
    (again.org, again.person) = (None, None);
    dir.adds(vec![again]);
    let ledger = dir.ledger();
    assert_eq!(ids(&ledger), ["a", "b", "c"]);
    assert_eq!(ledger.rows[0], row("a", "s1", "2026-01", 9));
    // With another time it goes to that month, and cut off between the two it counts once.
    let before = dir.all();
    dir.adds(vec![row("a", "s1", "2026-03", 9)]);
    let after = dir.all();
    assert!(!after.contains_key("usage/2026-01.json"));
    let mut cut = before.clone();
    cut.insert(
        "usage/2026-03.json".into(),
        after["usage/2026-03.json"].clone(),
    );
    dir.put(&cut);
    assert_eq!(ids(&dir.ledger()).len(), 3);
    dir.adds(vec![row("a", "s1", "2026-03", 9)]);
    assert_eq!(dir.all(), after);
}

#[test]
fn a_row_that_goes_to_another_month_is_in_a_file_all_the_time() {
    // Later, earlier, and two that change places.
    let moves = [
        vec![row("a", "s1", "2026-03", 9)],
        vec![row("c", "s2", "2026-01", 9)],
        vec![row("a", "s1", "2026-03", 9), row("c", "s2", "2026-01", 9)],
    ];
    for fresh in moves {
        let dir = Dir::new();
        dir.adds(three());
        // The first step alone, which is where a cut leaves the most to do.
        let was = dir.ledger();
        let mut next = merge(
            was.clone(),
            fresh.clone(),
            Map::new(),
            &Map::new(),
            &mut BTreeSet::new(),
        )
        .unwrap();
        let moved: Vec<Row> = was
            .rows
            .into_iter()
            .filter(|r| fresh.iter().any(|f| f.id == r.id))
            .collect();
        save_moved(&dir.file(), &mut next, moved.clone()).unwrap();
        let files = dir.all();
        for (old, new) in moved.iter().zip(&fresh) {
            for row in [old, new] {
                let text = &files[&format!("usage/{}.json", month(row))];
                assert!(text.contains(&serde_json::to_string(row).unwrap()));
            }
        }
        assert_eq!(dir.ledger().rows.len(), 3);
        assert_eq!(dir.adds(fresh), next);
        assert_eq!(dir.ledger(), next);
    }
}

#[test]
fn an_earlier_versions_file_is_taken_in_wherever_that_is_cut_off() {
    let dir = Dir::new();
    dir.older(&three());
    let before = dir.all();
    let whole = dir.ledger();
    assert_eq!(
        (whole.rows.len(), whole.sources.len(), whole.hooks.len()),
        (3, 2, 2)
    );
    // Reading writes nothing; the first write takes it in, also with nothing new.
    assert_eq!(dir.all(), before);
    assert_eq!(dir.adds(vec![]), whole);
    let after = dir.all();
    assert!(!after.contains_key("usage.json"));
    assert_eq!(dir.ledger(), whole);
    // Its files are written in this order, and usage.json goes last.
    for done in 0..=after.len() {
        let mut cut = before.clone();
        cut.extend(after.iter().take(done).map(|(k, v)| (k.clone(), v.clone())));
        dir.put(&cut);
        assert_eq!(dir.ledger(), whole, "{done} files");
        let shown = refresh(
            &dir.file(),
            read(&dir.file()).unwrap(),
            vec![],
            Map::new(),
            &Map::new(),
        );
        assert_eq!(shown.unwrap(), whole);
        assert_eq!(dir.all(), after, "{done} files");
    }
}

#[test]
fn what_an_older_mesa_writes_beside_is_taken_in_and_counted_once() {
    let dir = Dir::new();
    dir.adds(three());
    // It sees no ledger, reads one transcript again and one that is new.
    let mut again = row("b", "s1", "2026-02", 7);
    (again.org, again.person) = (None, None);
    let kept = read(&dir.file()).unwrap();
    dir.older(&[again, row("e", "s3", "2026-03", 5)]);
    assert_eq!(ids(&dir.ledger()), ["a", "b", "c", "e"]);
    // A refresh that began before it wrote takes it in too.
    let new = vec![row("f", "s2", "2026-03", 6)];
    let after = add(&dir.file(), kept, new, Map::new(), &Map::new()).unwrap();
    assert_eq!(ids(&after), ["a", "b", "c", "e", "f"]);
    assert_eq!(after.rows[1], row("b", "s1", "2026-02", 7));
    assert!(after.sources.contains_key("s3") && after.hooks.contains_key("s3"));
    assert!(!dir.file().exists());
    assert_eq!(dir.ledger(), after);
}

#[test]
fn a_removed_session_goes_from_every_file_wherever_that_is_cut_off() {
    let dir = Dir::new();
    dir.adds(three());
    dir.older(&[row("g", "s1", "2026-03", 1)]);
    let before = dir.all();
    remove(&dir.file(), &|id| id == "s1").unwrap();
    let after = dir.all();
    let names: Vec<&str> = after.keys().map(String::as_str).collect();
    assert_eq!(names, ["usage/2026-03.json", "usage/stamps.json"]);
    let left = dir.ledger();
    assert_eq!(ids(&left), ["c"]);
    assert!(left.sources.is_empty() && left.hooks.is_empty());
    // From the first step on it is gone as a whole.
    let mut cut = before;
    cut.insert("usage/removing.json".into(), "[\"s1\"]".into());
    for step in ["usage/2026-01.json", "usage/2026-02.json", "usage.json", ""] {
        dir.put(&cut);
        assert_eq!(dir.ledger(), left, "before {step}");
        let recent = crate::usage::recent::rows(&dir.file(), 0).unwrap();
        assert_eq!(recent, left.rows, "before {step}");
        dir.adds(vec![]);
        assert_eq!(dir.all(), after, "before {step}");
        cut.remove(step);
    }
    // Nothing of a session that has nothing is no reason to write.
    remove(&dir.file(), &|id| id == "none").unwrap();
    assert_eq!(dir.all(), after);
}

#[test]
fn two_that_write_at_once_lose_nothing() {
    let dir = Dir::new();
    dir.older(&three());
    std::thread::scope(|scope| {
        for writer in 0..4 {
            let dir = &dir;
            scope.spawn(move || {
                for n in 0..10 {
                    let id = format!("w{writer}-{n}");
                    dir.adds(vec![row(&id, "s4", &format!("2026-0{}", 1 + n % 4), n)]);
                }
            });
        }
        for _ in 0..50 {
            assert!(dir.ledger().rows.len() >= 3);
        }
    });
    assert_eq!(dir.ledger().rows.len(), 43);
}
