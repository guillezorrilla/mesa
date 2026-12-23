//! What a checkout takes on disk: measured with `du`, kept for ten minutes in the profile's
//! worktree-sizes.json, added up, and as text.

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::js_json::number;
use crate::shared::state::{Change, change_json, iso, now_ms};

/// Each of `paths`' size in bytes, null when it cannot be measured, and when it was measured; one
/// measured in the last ten minutes is reused unless `refresh`.
pub(crate) fn sizes_of(
    call: &Call,
    paths: &[String],
    refresh: bool,
) -> Result<Vec<(Value, String)>, Failure> {
    let file = crate::profile::context::path_of(call, "worktreeSizes");
    let measured = measure(Path::new(&file), paths, refresh)?;
    Ok(measured
        .into_iter()
        .map(|(bytes, at)| (bytes.map_or(Value::Null, number), at))
        .collect())
}

/// The `sizeBytes` of `rows` together; one not measured adds nothing.
pub(crate) fn total_bytes(rows: &[Value]) -> f64 {
    rows.iter().filter_map(|r| r["sizeBytes"].as_f64()).sum()
}

/// FRESH_MS: how long a measured size, or a null one, is reused.
const FRESH_MS: i64 = 10 * 60_000;

/// worktrees/sizes.ts `measureSizes`: each path's size on disk (`du -sk`, four at once, 60 s
/// each) and when it was measured, reused from the cache `file` for 10 minutes unless
/// `refresh`; a size that cannot be measured is null. New sizes are written back under the lock.
fn measure(
    file: &Path,
    paths: &[String],
    refresh: bool,
) -> Result<Vec<(Option<f64>, String)>, Failure> {
    let now = now_ms();
    let at = iso(now);
    // readCache: a cache that does not read is dropped.
    let entry = |v: &Value| {
        let o = v.as_object()?;
        let fine = o.len() == 2
            && (o.get("bytes")?.is_null() || o["bytes"].is_number())
            && o.get("at")?.is_string();
        fine.then_some(())
    };
    let valid = |v: &Value| {
        v.as_object()
            .is_some_and(|m| m.values().all(|e| entry(e).is_some()))
    };
    let cached = match crate::shared::state::read_json(file) {
        Some(Some(v)) if valid(&v) => v,
        Some(None) => json!({}),
        _ => {
            let _ = std::fs::remove_file(file);
            json!({})
        }
    };
    let young = |hit: &Value| {
        hit["at"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_ms)
            .is_some_and(|t| now - t < FRESH_MS)
    };
    let mut measured: Vec<(Option<f64>, String)> = Vec::new();
    for chunk in paths.chunks(4) {
        let sizes: Vec<(Option<f64>, String)> = std::thread::scope(|s| {
            let runs: Vec<_> = chunk
                .iter()
                .map(|path| {
                    let hit = cached.get(path).filter(|h| !refresh && young(h)).cloned();
                    let at = at.clone();
                    s.spawn(move || match hit {
                        Some(hit) => (
                            hit["bytes"].as_f64(),
                            hit["at"].as_str().unwrap_or_default().to_owned(),
                        ),
                        None => {
                            let du = crate::shared::process::run("du", &["-sk", path], 60);
                            (du.filter(|r| r.ok).and_then(|r| du_bytes(&r.stdout)), at)
                        }
                    })
                })
                .collect();
            runs.into_iter()
                .map(|r| r.join().unwrap_or((None, String::new())))
                .collect()
        });
        measured.extend(sizes);
    }
    let news: Vec<(&String, &(Option<f64>, String))> = paths
        .iter()
        .zip(&measured)
        .filter(|(path, (_, at))| cached[path.as_str()]["at"].as_str() != Some(at.as_str()))
        .collect();
    if !news.is_empty() {
        let changed = change_json::<(), Failure>(file, |current| {
            let mut kept = serde_json::Map::new();
            if let Some(current) = current.and_then(Value::as_object) {
                for (path, size) in current {
                    if young(size) {
                        kept.insert(path.clone(), size.clone());
                    }
                }
            }
            for (path, (bytes, at)) in &news {
                let bytes = bytes.map_or(Value::Null, number);
                kept.insert((*path).clone(), json!({"bytes": bytes, "at": at}));
            }
            Change::Next(Value::Object(kept), ())
        });
        match changed {
            Some(Ok(())) => {}
            Some(Err(failure)) => return Err(failure),
            None => return Err(crate::profile::fresh::unchanged(file)),
        }
    }
    Ok(measured)
}

/// sizes.ts `duBytes`: bytes from `du -sk`'s first field (kibibytes), when it is a number.
fn du_bytes(output: &str) -> Option<f64> {
    let trimmed = crate::shared::formats::schema::js_trim(output);
    let first = trimmed.split_whitespace().next().unwrap_or_default();
    let kib = crate::shared::formats::js_json::number_of(first);
    (!trimmed.is_empty() && kib.is_finite()).then_some(kib * 1024.0)
}

/// lib/format.ts `formatBytes`: bytes in B, KB, MB, GB or TB, one decimal past B.
pub(crate) fn format_bytes(bytes: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut value, mut unit) = (bytes, 0);
    // 999.95 KB would print as 1000.0 KB: it reads as the next unit.
    while value >= 999.95 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", crate::shared::formats::js_json::number_text(value))
    } else {
        format!(
            "{} {}",
            crate::shared::formats::js_json::to_fixed(value, 1),
            UNITS[unit]
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{du_bytes, format_bytes, total_bytes};
    use serde_json::json;

    #[test]
    fn sizes_read_and_print_as_core_does() {
        assert_eq!(du_bytes("12\t/x\n"), Some(12288.0));
        assert_eq!(du_bytes("du: x: No such file"), None);
        assert_eq!(du_bytes(""), None);
        assert_eq!(format_bytes(512.0), "512 B");
        assert_eq!(format_bytes(999_950.0), "1.0 MB");
        assert_eq!(format_bytes(5_400_000.0), "5.4 MB");
    }

    #[test]
    fn a_size_not_measured_adds_nothing() {
        assert_eq!(
            total_bytes(&[json!({"sizeBytes": 5}), json!({"sizeBytes": null})]),
            5.0
        );
    }
}
