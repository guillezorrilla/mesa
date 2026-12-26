//! News of the sessions for a caller on a machine, who cannot watch its files (ADR-0048):
//!   caller: {"id","events":true}         server: {"event":"sessions"} after each change
//! The same line asks for news of the vault, {"event":"vault"}: vault/history.rs. With "quiet":<seconds>,
//! as in any request, the caller says that it writes something, an empty line too, more often than that: SSH may not tell for
//! hours that a caller is gone, so after as long without a byte the server ends.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::Value;

/// How often the folders are looked at.
const LOOK: Duration = Duration::from_millis(700);

/// What a person or an agent sets in a record. The rest is left out: reading the sessions writes
/// some of it, and news of that would have the caller read them again, without end.
const SET: [&str; 6] = [
    "name",
    "goal",
    "progress",
    "workflowStatus",
    "archivedAt",
    "endedAt",
];

/// A file as it was at a look: its size and time, and of a record what is in `SET`.
type Seen = BTreeMap<std::ffi::OsString, (u64, Option<SystemTime>, Vec<Value>)>;

/// From now on, in a thread of its own, calls `changed` when a hook wrote an event, a session came or went, or what is set in one
/// changed, until it says to stop.
/// shortcut: a look at each file's size and time every 700 ms; the system's own watch (the phone's
/// row_files.rs) would still need this comparison, worth it once a profile keeps thousands of them.
pub fn watch(sessions: PathBuf, changed: impl Fn() -> bool + Send + 'static) {
    // Looked at before this returns, so what changes once the caller has its answer is news.
    let mut last = look(&sessions, &(Seen::new(), Seen::new()));
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(LOOK);
            let now = look(&sessions, &last);
            let news = differs(&last, &now);
            last = now;
            if news && !changed() {
                return;
            }
        }
    });
}

/// The event files and the records.
fn look(sessions: &Path, last: &(Seen, Seen)) -> (Seen, Seen) {
    let files = |dir: &Path, ext: &str, read: &dyn Fn(&Path) -> Vec<Value>, last: &Seen| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|e| e == ext))
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                let (name, size, at) = (entry.file_name(), meta.len(), meta.modified().ok());
                let set = match last.get(&name) {
                    Some(same) if (same.0, same.1) == (size, at) => same.2.clone(),
                    _ => read(&entry.path()),
                };
                Some((name, (size, at, set)))
            })
            .collect::<Seen>()
    };
    let set = |path: &Path| {
        let text = std::fs::read(path).unwrap_or_default();
        let record: Value = serde_json::from_slice(&text).unwrap_or_default();
        SET.iter().map(|key| record[*key].clone()).collect()
    };
    (
        files(&sessions.join("events"), "jsonl", &|_| vec![], &last.0),
        files(sessions, "json", &set, &last.1),
    )
}

fn differs(last: &(Seen, Seen), now: &(Seen, Seen)) -> bool {
    let set = |records: &Seen| -> Vec<_> {
        let each = records.iter();
        each.map(|(name, seen)| (name.clone(), seen.2.clone()))
            .collect()
    };
    last.0 != now.0 || set(&last.1) != set(&now.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hooks_line_a_new_session_and_a_new_name_are_changes_and_a_look_is_none() {
        let dir = std::env::temp_dir().join(format!("mesa-changes-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("events")).unwrap();
        std::fs::write(dir.join("a.json"), "{}").unwrap();
        let mut last = look(&dir, &(Seen::new(), Seen::new()));
        let mut news = |file: &str, text: &str| {
            std::fs::write(dir.join(file), text).unwrap();
            let now = look(&dir, &last);
            let news = differs(&last, &now);
            last = now;
            news
        };
        assert!(!news("a.json", r#"{"lastState":{"state":"idle"}}"#));
        assert!(news("events/a.jsonl", "{}\n"));
        assert!(news("b.json", "{}"));
        assert!(news("a.json", r#"{"name":"Tide table"}"#));
        assert!(!news("a.json", r#"{"name":"Tide table","looked":1}"#));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
