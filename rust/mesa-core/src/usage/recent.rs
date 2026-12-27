//! The end of the usage ledger, read without the rest: its rows are kept oldest first (ledger.rs
//! `merge`), and a week of them is a small part of a month's file, or of the hundreds of megabytes of
//! the one file of the versions before.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::shared::formats::schema::iso_ms;
use crate::usage::files;
use crate::usage::ledger::{self, Row};

/// How each row begins. Its quotes would be escaped inside a string, and nothing else in the file
/// begins with an id.
const ROW: &[u8] = br#"{"id":""#;
/// How much is read to find a row: many times a row.
const PIECE: u64 = 64 * 1024;
/// Rows are sorted by their times as text, which may differ from the times by less than a second.
const SLACK_MS: i64 = 60_000;

/// The rows of the ledger in `file` from `since` on, none when there is no file, as they are:
/// nothing is read again, written or locked. `None` for one that does not read.
pub(crate) fn rows(file: &Path, since: i64) -> Option<Vec<Row>> {
    let recent = |row: &Row| iso_ms(&row.at).is_some_and(|at| at >= since);
    let first = crate::shared::state::iso(since - SLACK_MS);
    // First, as it goes only once the months have what is in it.
    let old = [file.to_owned()].into_iter().filter(|file| file.exists());
    let mut all: Vec<_> = old.collect();
    let months = files::months(file).into_iter();
    all.extend(
        months
            .filter(|(month, _)| first.get(..7).is_none_or(|first| month.as_str() >= first))
            .map(|(_, path)| path),
    );
    let mut rows = Vec::new();
    for path in all {
        match tail(&path, since - SLACK_MS) {
            Some(more) => rows.extend(more),
            // Not as Mesa writes it (another hand's spaces, no rows), or just taken in: read whole.
            None => {
                let whole = ledger::read(file)?.0.rows;
                return Some(whole.into_iter().filter(recent).collect());
            }
        }
    }
    let removing = files::removing(file)?;
    rows.retain(|row| recent(row) && !removing.contains(&row.session));
    // A row may be in two files until a write is done (files.rs).
    let mut ids = HashSet::new();
    rows.retain(|row| ids.insert(row.id.clone()));
    if rows.iter().any(|row| row.agent == "antigravity") {
        ledger::sort(&mut rows);
    }
    Some(rows)
}

/// The rows from the last one before `since` on; `None` when the file is not laid out as Mesa's.
fn tail(file: &Path, since: i64) -> Option<Vec<Row>> {
    let mut file = File::open(file).ok()?;
    let (mut from, mut to) = (0, file.metadata().ok()?.len());
    while to - from > PIECE {
        let middle = from + (to - from) / 2;
        file.seek(SeekFrom::Start(middle)).ok()?;
        let mut piece = Vec::new();
        (&file).take(PIECE).read_to_end(&mut piece).ok()?;
        // No row begins here: past the last one, or in one longer than any.
        let early = match starts(&piece) {
            None => false,
            Some(at) => match next(&piece[at..]) {
                Some((row, _)) => iso_ms(&row.at)? < since,
                None => return None,
            },
        };
        if early { from = middle } else { to = middle }
    }
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut rest = Vec::new();
    file.read_to_end(&mut rest).ok()?;
    let mut at = starts(&rest)?;
    let mut rows = Vec::new();
    loop {
        let (row, length) = next(&rest[at..])?;
        rows.push(row.valid().then_some(row)?);
        at += length;
        match rest.get(at)? {
            b',' => at += 1,
            b']' => return Some(rows),
            _ => return None,
        }
    }
}

fn starts(bytes: &[u8]) -> Option<usize> {
    bytes.windows(ROW.len()).position(|piece| piece == ROW)
}

/// The row that `bytes` begin with, and its length.
fn next(bytes: &[u8]) -> Option<(Row, usize)> {
    let mut read = serde_json::Deserializer::from_slice(bytes).into_iter::<Row>();
    let row = read.next()?.ok()?;
    Some((row, read.byte_offset()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const DAY: i64 = 86_400_000;

    fn row(n: i64) -> Value {
        json!({"id": format!("m{n}"), "session": "ab12cd34", "agent": "claude",
            "nativeSessionId": r#"a "quoted" {"id":"x"} one"#, "at": crate::shared::state::iso(n * DAY / 1000),
            "source": "claude-transcript",
            "tokens": {"input": n, "output": 1, "cacheRead": 0, "cacheWrite": 0,
                "cacheWrite5m": null, "cacheWrite1h": null},
            "priceVersion": null, "estimatedCostUsd": null})
    }

    #[test]
    fn the_end_of_the_ledger_is_what_the_whole_of_it_has_since_then() {
        let dir = std::env::temp_dir().join(format!(
            "mesa-recent-{}",
            crate::shared::state::uuid().unwrap()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("usage.json");
        assert_eq!(rows(&file, 0), Some(vec![]));
        let hooks: Value = (0..2000)
            .map(|n| {
                (
                    format!("{n:08}"),
                    json!({"offset": n, "nativeIds": ["n"], "changedIds": []}),
                )
            })
            .collect::<serde_json::Map<_, _>>()
            .into();
        for count in [0, 1, 7000] {
            let all: Vec<Value> = (0..count).map(row).collect();
            let ledger = json!({"rows": all, "sources": {}, "hooks": hooks});
            let texts = [
                serde_json::to_string(&ledger).unwrap() + "\n",
                serde_json::to_string_pretty(&ledger).unwrap(),
                // The first ledgers were the rows alone.
                serde_json::to_string(&all).unwrap(),
            ];
            for text in texts {
                std::fs::write(&file, text).unwrap();
                let whole = ledger::read(&file).unwrap().0.rows;
                for since in [-DAY, 0, 1, 3 * DAY, 6 * DAY + DAY / 2, 7 * DAY, 9 * DAY] {
                    let wanted: Vec<Row> = whole
                        .iter()
                        .filter(|r| iso_ms(&r.at).unwrap() >= since)
                        .cloned()
                        .collect();
                    assert_eq!(rows(&file, since).unwrap(), wanted, "{count} rows, {since}");
                }
            }
        }
        // The same in a file for each month, as a write leaves it.
        std::fs::remove_file(&file).unwrap();
        let all: Vec<Row> = (0..400)
            .map(|n| {
                let mut one = row(n);
                one["at"] = json!(crate::shared::state::iso(n * DAY));
                serde_json::from_value(one).unwrap()
            })
            .collect();
        let none = serde_json::Map::new();
        let read = ledger::read(&file).unwrap();
        ledger::add(&file, read, all.clone(), none.clone(), &none).unwrap();
        for since in [0, 45 * DAY, 390 * DAY, 400 * DAY] {
            let wanted = &all[usize::try_from(since / DAY).unwrap()..];
            assert_eq!(rows(&file, since).unwrap(), wanted);
        }
        std::fs::write(&file, r#"{"rows":[{"id":"cut"#).unwrap();
        assert!(rows(&file, 0).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
