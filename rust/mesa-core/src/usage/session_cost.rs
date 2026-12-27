//! usage/session-cost.ts `sessionCost`: a Claude session's estimated cost so far, for its status
//! line. Each call reads only the lines its transcripts gained since the last, kept in the
//! session's own tally (`sessions/costs/<id>.json`); the usage ledger is never read or written.
//! It counts as the ledger does (usage/service.rs): the same readings, prices, native ids and window.

use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::shared::formats::js_json::number;

/// How many bytes before a read offset the tally hashes (`TAIL_BYTES`).
const TAIL_BYTES: u64 = 256;

/// The estimated cost of session `record` in profile folder `sessions`; `None` when unknown: no
/// Claude session, no transcript yet, a native identity lost, a reading without a price, or
/// anything that does not read (sessionCost's throw, which the status line reads as unknown).
pub fn cost(sessions: &Path, costs: &Path, config: &Path, record: &Value) -> Option<f64> {
    if record["agent"] != "claude" {
        return None;
    }
    let id = record["id"].as_str()?;
    let root = config.parent()?;
    let config = if config.exists() {
        crate::profile::config::load(config)??
    } else {
        Value::Null
    };
    let pricing = crate::usage::pricing::Pricing::new(
        super::catalog::read(root),
        config["usage"]["prices"].as_object(),
    )?;
    let prices = pricing.version();
    let file = costs.join(format!("{id}.json"));
    let mut tally = read_tally(&file, &prices);
    let before = crate::shared::formats::js_json::compact(&tally);
    let transcripts: Vec<String> = tally["transcripts"].as_object()?.keys().cloned().collect();
    let (native_ids, hook, lost) = crate::usage::service::native_ids(
        &sessions.join("events"),
        record,
        Some(&tally["hook"]),
        &transcripts,
    )?;
    tally["hook"] = hook;
    let mut missing = lost || native_ids.is_empty();
    for native in &native_ids {
        let known = tally["transcripts"][native]
            .as_str()
            .filter(|k| Path::new(k).exists())
            .map(std::path::PathBuf::from);
        let transcript = match known {
            Some(k) => Some(k),
            None => crate::usage::readers::transcript("claude", native)?,
        };
        let Some(transcript) = transcript else {
            missing = true;
            continue;
        };
        tally["transcripts"][native] = json!(transcript.to_str()?);
        let sources = crate::usage::readers::files("claude", &transcript)?;
        // A file rewritten rather than appended to: its native session is counted again.
        let mut rewritten = false;
        for source in &sources {
            if let Some(read) = tally["files"].get(source.to_str()?) {
                rewritten |= !appended_only(source, read)?;
            }
        }
        if rewritten {
            let prefix = format!("claude:{native}:");
            let names: Vec<&str> = sources.iter().filter_map(|s| s.to_str()).collect();
            tally["files"]
                .as_object_mut()?
                .retain(|k, _| !names.contains(&k.as_str()));
            tally["readings"]
                .as_object_mut()?
                .retain(|k, _| !k.starts_with(&prefix));
        }
        for source in &sources {
            let name = source.to_str()?;
            let meta = std::fs::metadata(source).ok()?;
            let (size, mtime) = (meta.len(), crate::usage::service::mtime_ms(&meta)?);
            let read = tally["files"].get(name).cloned();
            if let Some(r) = &read
                && r["size"].as_f64() == Some(size as f64)
                && r["mtimeMs"].as_f64() == Some(mtime)
            {
                continue;
            }
            let from = read
                .as_ref()
                .and_then(|r| r["offset"].as_u64())
                .unwrap_or(0);
            let mut readings = Vec::new();
            let offset = scan_lines(source, size, from, |line| {
                readings.push(crate::usage::readers::claude_reading(line, id, native));
            })?;
            for reading in readings {
                let Some(reading) = reading? else { continue };
                let row: crate::usage::ledger::Row = serde_json::from_value(reading).ok()?;
                let (model, tier) = (row.model.as_deref(), row.tier.as_deref());
                let (_, cost) = pricing.price(model, tier, &row.tokens);
                tally["readings"][row.id] = json!({"at": row.at, "cost": cost.map(number)});
            }
            tally["files"][name] = json!({"offset": offset, "size": size,
                "mtimeMs": number(mtime), "tail": tail_of(source, offset)?});
        }
    }
    let after = crate::shared::formats::js_json::compact(&tally);
    if after != before {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(costs)
            .ok()?;
        crate::shared::state::write_atomic(&file, format!("{after}\n").as_bytes(), 0o600)?;
    }
    if missing {
        return None;
    }
    let within = crate::usage::service::window(sessions, record)?.ok()?;
    let mut total = 0.0;
    for reading in tally["readings"].as_object()?.values() {
        if !within(crate::shared::formats::schema::iso_ms(
            reading["at"].as_str()?,
        )?) {
            continue;
        }
        total += reading["cost"].as_f64()?;
    }
    Some(total)
}

/// `readTally`: the tally as kept when it reads and counted at these prices, else a fresh one.
fn read_tally(file: &Path, prices: &str) -> Value {
    let kept = std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter(|t| valid(t) && t["prices"] == prices);
    kept.unwrap_or_else(|| {
        json!({"prices": prices, "hook": {"offset": 0, "nativeIds": [], "changedIds": []},
            "transcripts": {}, "files": {}, "readings": {}})
    })
}

/// `TallySchema`: a strict object of its five parts.
fn valid(t: &Value) -> bool {
    let Some(o) = t.as_object() else { return false };
    let only = |o: &Map<String, Value>, keys: &[&str]| {
        o.len() == keys.len() && keys.iter().all(|k| o.contains_key(*k))
    };
    let each =
        |v: &Value, ok: &dyn Fn(&Value) -> bool| v.as_object().is_some_and(|m| m.values().all(ok));
    let count = |v: &Value| v.as_u64().is_some();
    only(o, &["prices", "hook", "transcripts", "files", "readings"])
        && o["prices"].is_string()
        && crate::usage::ledger::hook_of(&o["hook"]).is_some()
        && each(&o["transcripts"], &Value::is_string)
        && each(&o["files"], &|f| {
            f.as_object().is_some_and(|f| {
                only(f, &["offset", "size", "mtimeMs", "tail"])
                    && count(&f["offset"])
                    && count(&f["size"])
                    && f["mtimeMs"].is_number()
                    && f["tail"].is_string()
            })
        })
        && each(&o["readings"], &|r| {
            r.as_object().is_some_and(|r| {
                only(r, &["at", "cost"])
                    && r["at"].is_string()
                    && (r["cost"].is_null() || r["cost"].is_number())
            })
        })
}

/// `appendedOnly`: the same size and mtime, or larger with the bytes before the offset unchanged.
fn appended_only(file: &Path, read: &Value) -> Option<bool> {
    let meta = std::fs::metadata(file).ok()?;
    let size = read["size"].as_f64()?;
    if meta.len() as f64 == size {
        return Some(crate::usage::service::mtime_ms(&meta)? == read["mtimeMs"].as_f64()?);
    }
    Some(
        meta.len() as f64 > size
            && tail_of(file, read["offset"].as_u64()?)?.as_str() == read["tail"].as_str()?,
    )
}

/// `tailOf`: a hash of the bytes just before `offset`, the same after an append.
fn tail_of(file: &Path, offset: u64) -> Option<String> {
    let start = offset.saturating_sub(TAIL_BYTES);
    let mut f = std::fs::File::open(file).ok()?;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    f.take(offset - start).read_to_end(&mut bytes).ok()?;
    Some(
        Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

/// lib/file-lines.ts `scanLines`: each complete line from `offset` (from the start when the file
/// is shorter) up to `size`; the offset after the last complete line.
fn scan_lines(file: &Path, size: u64, offset: u64, mut on_line: impl FnMut(&str)) -> Option<u64> {
    let start = if offset <= size { offset } else { 0 };
    let mut f = std::fs::File::open(file).ok()?;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    f.take(size - start).read_to_end(&mut bytes).ok()?;
    let mut from = 0;
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\n' {
            on_line(&String::from_utf8_lossy(&bytes[from..i]));
            from = i + 1;
        }
    }
    Some(start + from as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read_once_and_a_partial_one_waits() {
        let dir = std::env::temp_dir().join(format!("session-cost-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.jsonl");
        std::fs::write(&file, "a\nb\nc").unwrap();
        let mut seen = Vec::new();
        let end = scan_lines(&file, 5, 0, |l| seen.push(l.to_owned())).unwrap();
        assert_eq!((seen, end), (vec!["a".to_owned(), "b".to_owned()], 4));
        let mut again = Vec::new();
        let end = scan_lines(&file, 5, 4, |l| again.push(l.to_owned())).unwrap();
        assert_eq!((again.len(), end), (0, 4));
        assert_eq!(tail_of(&file, 4).unwrap().len(), 64);
        let stale = json!({"prices": "x", "hook": {"offset": 0, "nativeIds": [], "changedIds": []},
            "transcripts": {}, "files": {}, "readings": {}});
        assert!(valid(&stale));
        assert_eq!(read_tally(&dir.join("none.json"), "y")["prices"], "y");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
