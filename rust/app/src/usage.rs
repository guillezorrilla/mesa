//! `mesa usage`: usage/service.ts `usageService(ctx).list`. Each readable session record's native
//! ids (its record's, its sources', its hook events', usage/sources.ts), each one's transcript read
//! again only when it changed (usage_readers.rs), the readings in its window merged into the
//! profile's ledger (usage/store.ts, written as changeJson writes it), priced
//! (usage_pricing.rs) and summed by local day and period (usage/summary.ts). Everything that can
//! refuse is settled before the ledger is written; a ledger another process changed meanwhile
//! goes to the original.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::js_json::number;
use crate::output::say_js_data;
use crate::state::Change;

/// What `list` gives its callers: the report, its rows and unknowns, and the records it read.
pub struct Listed {
    pub report: Value,
    pub rows: Vec<Value>,
    pub unknown: Vec<(String, String)>,
    pub records: Vec<Value>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn iso_times_read_as_v8_reads_them() {
        assert_eq!(super::iso_ms("1970-01-01T00:00:01.2345Z"), Some(1234));
        assert_eq!(
            super::iso_ms("2026-12-12T00:00:00Z"),
            Some(1_797_033_600_000)
        );
        assert_eq!(super::iso_ms("2026-12-12 00:00:00"), None);
    }
}

/// `Date.parse` of a time zod's `z.iso.datetime()` passed: V8 keeps three fraction digits.
pub fn iso_ms(s: &str) -> Option<i64> {
    if !crate::schema::iso_datetime(s) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let days = crate::daily::days_from_civil(n(0..4)?, n(5..7)?, n(8..10)?);
    let fraction = s[19..s.len() - 1].strip_prefix('.').unwrap_or("");
    let millis = format!("{:0<3}", &fraction[..fraction.len().min(3)])
        .parse::<i64>()
        .ok()?;
    Some(((days * 24 + n(11..13)?) * 60 + n(14..16)?) * 60_000 + n(17..19)? * 1000 + millis)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// The ledger as LedgerFile parses it: each part in its schema's key order; `None` for one that
/// does not parse (core throws) or this cannot keep in JS's key order.
#[derive(Clone, PartialEq)]
struct Ledger {
    rows: Vec<Value>,
    sources: Map<String, Value>,
    hooks: Map<String, Value>,
}

fn ledger_of(value: Option<&Value>) -> Option<Ledger> {
    let empty = Ledger {
        rows: Vec::new(),
        sources: Map::new(),
        hooks: Map::new(),
    };
    let Some(value) = value else {
        return Some(empty);
    };
    let rows_of = |v: &Value| -> Option<Vec<Value>> { v.as_array()?.iter().map(row_of).collect() };
    match value {
        Value::Array(_) => Some(Ledger {
            rows: rows_of(value)?,
            ..empty
        }),
        Value::Object(o) => {
            if o.keys()
                .any(|k| !["rows", "sources", "hooks"].contains(&k.as_str()))
            {
                return None;
            }
            let entries =
                |v: &Value, each: fn(&Value) -> Option<Value>| -> Option<Map<String, Value>> {
                    v.as_object()?
                        .iter()
                        .map(|(k, v)| (!index_key(k)).then(|| Some((k.clone(), each(v)?)))?)
                        .collect()
                };
            Some(Ledger {
                rows: rows_of(o.get("rows")?)?,
                sources: entries(o.get("sources")?, source_of)?,
                hooks: match o.get("hooks") {
                    None => Map::new(),
                    Some(h) => entries(h, hook_of)?,
                },
            })
        }
        _ => None,
    }
}

/// A key JS puts first in an object (an array index), which `Map` here would not.
fn index_key(k: &str) -> bool {
    !k.is_empty()
        && k.bytes().all(|b| b.is_ascii_digit())
        && (k == "0" || !k.starts_with('0'))
        && k.len() <= 10
}

/// Picks `fields` of a strict object in order, each passing its check; `None` otherwise.
/// A field of a strict object: its name, whether it must be there, and its check.
type Field<'a> = (&'a str, bool, fn(&Value) -> bool);

fn pick(v: &Value, fields: &[Field]) -> Option<Value> {
    let o = v.as_object()?;
    if o.keys().any(|k| !fields.iter().any(|(n, _, _)| n == k)) {
        return None;
    }
    let mut out = Map::new();
    for (name, required, check) in fields {
        match o.get(*name) {
            None if *required => return None,
            None => {}
            Some(x) if check(x) => {
                out.insert((*name).to_owned(), x.clone());
            }
            Some(_) => return None,
        }
    }
    Some(Value::Object(out))
}

fn is_str(v: &Value) -> bool {
    v.is_string()
}
fn safe_int(v: &Value) -> bool {
    v.as_f64()
        .is_some_and(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
}
fn count_or_null(v: &Value) -> bool {
    v.is_null() || (safe_int(v) && v.as_f64().is_some_and(|n| n >= 0.0))
}

fn row_of(v: &Value) -> Option<Value> {
    let mut row = pick(
        v,
        &[
            ("id", true, is_str),
            ("session", true, is_str),
            ("agent", true, |v| {
                ["claude", "codex", "antigravity"].contains(&v.as_str().unwrap_or_default())
            }),
            ("nativeSessionId", true, is_str),
            ("model", false, is_str),
            ("at", true, |v| {
                v.as_str().is_some_and(crate::schema::iso_datetime)
            }),
            ("source", true, |v| {
                ["claude-transcript", "codex-rollout"].contains(&v.as_str().unwrap_or_default())
            }),
            ("tier", false, is_str),
            ("tokens", true, |v| v.is_object()),
            ("priceVersion", true, |v| v.is_null() || v.is_string()),
            ("estimatedCostUsd", true, |v| {
                v.is_null() || v.as_f64().is_some_and(|n| n >= 0.0)
            }),
        ],
    )?;
    let tokens = pick(
        &row["tokens"],
        &[
            ("input", true, count_or_null),
            ("output", true, count_or_null),
            ("cacheRead", true, count_or_null),
            ("cacheWrite", true, count_or_null),
            ("cacheWrite5m", true, count_or_null),
            ("cacheWrite1h", true, count_or_null),
        ],
    )?;
    row["tokens"] = tokens;
    Some(row)
}

fn source_of(v: &Value) -> Option<Value> {
    pick(
        v,
        &[
            ("session", true, is_str),
            ("nativeSessionId", true, is_str),
            ("file", true, is_str),
            ("size", true, safe_int),
            ("mtimeMs", true, Value::is_number),
            ("reader", true, |v| {
                safe_int(v) && v.as_f64().is_some_and(|n| n > 0.0)
            }),
        ],
    )
}

fn hook_of(v: &Value) -> Option<Value> {
    let strings = |v: &Value| v.as_array().is_some_and(|a| a.iter().all(Value::is_string));
    pick(
        v,
        &[
            ("offset", true, |v| {
                safe_int(v) && v.as_f64().is_some_and(|n| n >= 0.0)
            }),
            ("nativeIds", true, strings),
            ("changedIds", true, strings),
        ],
    )
}

/// `scanHookEvents` from `offset`: each complete line after it (from 0 when the log is now
/// shorter), and the offset after the last; `None` when unsure.
fn hook_lines(events: &Path, id: &str, offset: u64) -> Option<(Vec<Map<String, Value>>, u64)> {
    let file = events.join(format!("{id}.jsonl"));
    if !file.exists() {
        return Some((Vec::new(), offset));
    }
    let bytes = std::fs::read(&file).ok()?;
    let size = bytes.len() as u64;
    let start = if offset <= size { offset } else { 0 };
    let tail = &bytes[usize::try_from(start).ok()?..];
    let complete = tail.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let mut found = Vec::new();
    for line in tail[..complete].split(|b| *b == b'\n') {
        let line = String::from_utf8_lossy(line);
        if let Some(event) = crate::native_history::parsed(&line)?
            && event.get("event").is_some_and(Value::is_string)
            && event.get("at").is_some_and(Value::is_string)
        {
            found.push(event);
        }
    }
    Some((found, start + complete as u64))
}

/// Pushes `id` when it is new: a JS Set's insertion order.
fn add(set: &mut Vec<String>, id: &str) {
    if !set.iter().any(|x| x == id) {
        set.push(id.to_owned());
    }
}

/// `stat.mtimeMs`: seconds and nanoseconds as Node sums them.
fn mtime_ms(meta: &std::fs::Metadata) -> Option<f64> {
    let since = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(since.as_secs() as f64 * 1e3 + f64::from(since.subsec_nanos()) / 1e6)
}

/// `list(session)`: the synced report, its ledger written. `None` for the original.
pub fn list(call: &Call, session: Option<&str>) -> Option<Listed> {
    let config_file = PathBuf::from(crate::profile::path(call, "config")?);
    let config = if config_file.exists() {
        Some(crate::config::load(&config_file)??)
    } else {
        None
    };
    let usage_config = config
        .as_ref()
        .map(|c| c["usage"].clone())
        .unwrap_or(Value::Null);
    let ledger_file = PathBuf::from(crate::profile::path(call, "usage")?);
    let cached = ledger_of(crate::state::read_json(&ledger_file)?.as_ref())?;
    let sessions = PathBuf::from(crate::profile::path(call, "sessions")?);
    let events = PathBuf::from(crate::profile::path(call, "events")?);
    let (records, _) = crate::session_records::scan(&sessions)?;
    let mut fresh: Vec<Value> = Vec::new();
    let mut unknown: Vec<(String, String)> = Vec::new();
    let mut scanned = Map::new();
    let mut scanned_hooks = Map::new();
    for record in &records {
        let id = text(record, "id");
        let agent = text(record, "agent");
        if session.is_some_and(|s| s != id) || agent == "terminal" {
            continue;
        }
        // sessionNativeIds
        let prior_hook = cached.hooks.get(id);
        let list = |k: &str| -> Vec<String> {
            prior_hook
                .and_then(|h| h[k].as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        let (mut discovered, mut changed) = (list("nativeIds"), list("changedIds"));
        let offset = prior_hook.and_then(|h| h["offset"].as_f64()).unwrap_or(0.0) as u64;
        let (found, offset) = hook_lines(&events, id, offset)?;
        for event in found {
            if event.get("agent").and_then(Value::as_str) != Some(agent) {
                continue;
            }
            let native = match event.get("agentSessionId") {
                None | Some(Value::Null) | Some(Value::Bool(false)) => continue,
                Some(Value::String(s)) if s.is_empty() => continue,
                Some(Value::String(s)) => s.clone(),
                Some(_) => return None,
            };
            if event.get("event").and_then(Value::as_str) == Some("SessionIdentityChanged") {
                add(&mut changed, &native);
            } else {
                add(&mut discovered, &native);
            }
        }
        let mut native_ids: Vec<String> = Vec::new();
        if let Some(own) = record["agentSessionId"].as_str().filter(|s| !s.is_empty()) {
            add(&mut native_ids, own);
        }
        for source in cached.sources.values().filter(|s| s["session"] == id) {
            add(&mut native_ids, text(source, "nativeSessionId"));
        }
        for d in &discovered {
            add(&mut native_ids, d);
        }
        let lost = changed.iter().any(|c| !native_ids.contains(c));
        scanned_hooks.insert(
            id.to_owned(),
            json!({"offset": offset, "nativeIds": discovered, "changedIds": changed}),
        );
        if lost {
            unknown.push((id.to_owned(), "native session identity changed".into()));
        }
        if native_ids.is_empty() {
            unknown.push((id.to_owned(), "native session id is not available".into()));
            continue;
        }
        for native in &native_ids {
            let key = format!("{id}:{native}");
            let prior = cached.sources.get(&key);
            let prior_file = prior
                .and_then(|p| p["file"].as_str())
                .filter(|f| !f.is_empty() && Path::new(f).exists());
            let file = match prior_file {
                Some(f) => Some(PathBuf::from(f)),
                None => crate::usage_readers::transcript(agent, native)?,
            };
            let Some(file) = file.filter(|_| agent != "antigravity") else {
                unknown.push((id.to_owned(), format!("{agent} usage is unavailable")));
                continue;
            };
            let unreadable = || {
                (
                    id.to_owned(),
                    "native usage file could not be read".to_owned(),
                )
            };
            let files = crate::usage_readers::files(agent, &file)?;
            let stats: Option<Vec<std::fs::Metadata>> =
                files.iter().map(|f| std::fs::metadata(f).ok()).collect();
            let Some(stats) = stats else {
                unknown.push(unreadable());
                continue;
            };
            let size: u64 = stats.iter().map(std::fs::Metadata::len).sum();
            let mtime = stats
                .iter()
                .map(mtime_ms)
                .collect::<Option<Vec<f64>>>()?
                .into_iter()
                .fold(f64::NEG_INFINITY, f64::max);
            let file_text = file.to_str()?.to_owned();
            if let Some(p) = prior
                && p["file"] == file_text.as_str()
                && p["size"].as_f64() == Some(size as f64)
                && p["mtimeMs"].as_f64() == Some(mtime)
                && p["reader"].as_f64() == Some(5.0)
            {
                continue;
            }
            let readings = match crate::usage_readers::read(agent, &files, id, native) {
                Err(_) => {
                    unknown.push(unreadable());
                    continue;
                }
                Ok(readings) => readings?,
            };
            // sessionWindow, inside the same try: a resumer that does not read is unreadable too.
            let Ok(within) = window(&sessions, record)? else {
                unknown.push(unreadable());
                continue;
            };
            for reading in readings {
                if within(iso_ms(text(&reading, "at"))?) {
                    fresh.push(reading);
                }
            }
            scanned.insert(
                key,
                json!({"session": id, "nativeSessionId": native, "file": file_text,
                "size": size, "mtimeMs": number(mtime), "reader": 5}),
            );
        }
    }
    let prices = usage_config["prices"].as_object();
    let pricing = crate::usage_pricing::Pricing::new(prices)?;
    let next = merge(&cached, &fresh, &scanned, &scanned_hooks)?;
    let mut rows: Vec<Value> = Vec::new();
    for row in next
        .rows
        .iter()
        .filter(|r| session.is_none_or(|s| r["session"] == s))
    {
        let (version, cost) = pricing.price(row)?;
        let mut priced = row.clone();
        priced["priceVersion"] = version;
        priced["estimatedCostUsd"] = cost;
        rows.push(priced);
    }
    let now = crate::state::now_ms();
    let unknown_records: Vec<(String, i64, Option<i64>)> = records
        .iter()
        .filter(|r| unknown.iter().any(|(s, _)| s == text(r, "id")))
        .map(|r| {
            Some((
                text(r, "id").to_owned(),
                iso_ms(text(r, "startedAt"))?,
                match r.get("endedAt") {
                    None => None,
                    Some(e) => Some(iso_ms(e.as_str()?)?),
                },
            ))
        })
        .collect::<Option<_>>()?;
    let summary = summarize(&rows, now, &unknown_records)?;
    let threshold = |k: &str| usage_config[k].as_f64().unwrap_or(0.0);
    let mut alerts = Vec::new();
    for (period, key) in [
        ("today", "dailyAlertUsd"),
        ("7d", "weeklyAlertUsd"),
        ("month", "monthlyAlertUsd"),
    ] {
        let limit = threshold(key);
        if let Some(known) = summary["periods"][period]["estimatedCostUsd"].as_f64()
            && session.is_none()
            && limit > 0.0
            && known >= limit
        {
            alerts.push(json!({"period": period, "thresholdUsd": number(limit), "knownCostUsd": number(known)}));
        }
    }
    // Written last, from the ledger read above: one that changed since is the original's.
    let body = Value::Object(Map::from_iter([
        ("rows".to_owned(), Value::Array(next.rows.clone())),
        ("sources".to_owned(), Value::Object(next.sources.clone())),
        ("hooks".to_owned(), Value::Object(next.hooks.clone())),
    ]));
    crate::state::change_json_as::<(), ()>(
        &ledger_file,
        |v| Some(crate::js_json::pretty(v)),
        |current| {
            if ledger_of(current).as_ref() == Some(&cached) {
                Change::Next(body, ())
            } else {
                Change::Original
            }
        },
    )?
    .ok()?;
    let mut report = Map::new();
    report.insert("rows".into(), Value::Array(rows.clone()));
    report.insert(
        "unknown".into(),
        unknown
            .iter()
            .map(|(s, r)| json!({"session": s, "reason": r}))
            .collect(),
    );
    report.insert("alerts".into(), Value::Array(alerts));
    for (k, v) in summary.as_object()? {
        report.insert(k.clone(), v.clone());
    }
    Some(Listed {
        report: Value::Object(report),
        rows,
        unknown,
        records,
    })
}

/// usage/sources.ts `sessionWindow`: from its start until it ended or was resumed. `Ok(Err)` when
/// its resumer's record does not read (store.find throws).
#[allow(clippy::type_complexity)]
fn window(sessions: &Path, record: &Value) -> Option<Result<Box<dyn Fn(i64) -> bool>, ()>> {
    let resumed = match record["resumedBy"].as_str().filter(|s| !s.is_empty()) {
        None => None,
        Some(by) => match crate::session_records::find(sessions, by)? {
            Err(()) => return Some(Err(())),
            Ok(found) => found.map(|r| text(&r, "startedAt").to_owned()),
        },
    };
    let mut ends: Vec<String> = [record["endedAt"].as_str().map(str::to_owned), resumed]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect();
    ends.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let start = iso_ms(text(record, "startedAt"))?;
    let until = match ends.first() {
        None => None,
        Some(u) => Some(iso_ms(u)?),
    };
    Some(Ok(Box::new(move |at| {
        at >= start && until.is_none_or(|u| at < u)
    })))
}

/// usage/store.ts `merge`: fresh rows over the ledger's by id, sorted by time then id; sources
/// and hook stamps over the old.
fn merge(
    old: &Ledger,
    fresh: &[Value],
    scanned: &Map<String, Value>,
    hooks: &Map<String, Value>,
) -> Option<Ledger> {
    let mut rows: Vec<Value> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for row in old.rows.iter().chain(fresh) {
        let id = text(row, "id").to_owned();
        match at.get(&id) {
            Some(&i) => rows[i] = row.clone(),
            None => {
                at.insert(id, rows.len());
                rows.push(row.clone());
            }
        }
    }
    let collatable = |s: &str| crate::collate::locale_cmp(s, s).is_some();
    if !rows
        .iter()
        .all(|r| collatable(text(r, "at")) && collatable(text(r, "id")))
    {
        return None;
    }
    rows.sort_by(|a, b| {
        let by = |k: &str| {
            crate::collate::locale_cmp(text(a, k), text(b, k)).unwrap_or(std::cmp::Ordering::Equal)
        };
        by("at").then_with(|| by("id"))
    });
    let mut sources = old.sources.clone();
    for (k, v) in scanned {
        if index_key(k) {
            return None;
        }
        sources.insert(k.clone(), v.clone());
    }
    let mut next_hooks = old.hooks.clone();
    for (id, hook) in hooks {
        if index_key(id) {
            return None;
        }
        let prior = next_hooks.get(id);
        let union = |k: &str| -> Vec<Value> {
            let mut all: Vec<Value> = Vec::new();
            for v in prior
                .and_then(|p| p[k].as_array())
                .into_iter()
                .flatten()
                .chain(hook[k].as_array().into_iter().flatten())
            {
                if !all.contains(v) {
                    all.push(v.clone());
                }
            }
            all
        };
        let offset = prior
            .and_then(|p| p["offset"].as_f64())
            .unwrap_or(0.0)
            .max(hook["offset"].as_f64()?);
        let merged = json!({"offset": number(offset), "nativeIds": union("nativeIds"), "changedIds": union("changedIds")});
        next_hooks.insert(id.clone(), merged);
    }
    Some(Ledger {
        rows,
        sources,
        hooks: next_hooks,
    })
}

/// usage/summary.ts `usageTotals`: each field summed over the rows that know it, in their order;
/// null only when none does and some session is left out.
pub fn totals(rows: &[&Value], unknown: &[&str]) -> Value {
    let mut excluded: Vec<&str> = Vec::new();
    for id in unknown.iter().copied().chain(
        rows.iter()
            .filter(|r| r["estimatedCostUsd"].is_null())
            .map(|r| text(r, "session")),
    ) {
        if !excluded.contains(&id) {
            excluded.push(id);
        }
    }
    let sum = |read: &dyn Fn(&Value) -> Option<f64>| -> Value {
        let mut total: Option<f64> = None;
        for row in rows {
            if let Some(v) = read(row) {
                total = Some(total.unwrap_or(0.0) + v);
            }
        }
        match total {
            Some(t) => number(t),
            None if excluded.is_empty() => Value::from(0),
            None => Value::Null,
        }
    };
    json!({
        "events": rows.len(),
        "input": sum(&|r| r["tokens"]["input"].as_f64()),
        "output": sum(&|r| r["tokens"]["output"].as_f64()),
        "cacheRead": sum(&|r| r["tokens"]["cacheRead"].as_f64()),
        "cacheWrite": sum(&|r| r["tokens"]["cacheWrite"].as_f64()),
        "estimatedCostUsd": sum(&|r| r["estimatedCostUsd"].as_f64()),
        "excluded": excluded.len(),
    })
}

/// `byModel`: rows split by provider and model, in first-seen order.
fn by_model(rows: &[&Value]) -> Value {
    let mut buckets: Vec<((String, String), Vec<&Value>)> = Vec::new();
    for row in rows {
        let key = (
            text(row, "agent").to_owned(),
            row["model"].as_str().unwrap_or("unknown model").to_owned(),
        );
        match buckets.iter_mut().find(|(k, _)| *k == key) {
            Some((_, bucket)) => bucket.push(row),
            None => buckets.push((key, vec![row])),
        }
    }
    buckets.iter().map(|((agent, model), found)| json!({"agent": agent, "model": model, "totals": totals(found, &[])})).collect()
}

/// `summarizeUsage`: periods, the last 90 local days, and the 90 days by model and by provider.
/// `unknown` sessions (id, start, end) count in each span they overlap. `None` when a local
/// day is not sure.
pub fn summarize(
    rows: &[Value],
    now: i64,
    unknown: &[(String, i64, Option<i64>)],
) -> Option<Value> {
    let today = crate::local_time::day_number(now)?;
    let day_start = |back: i64| crate::local_time::midnight(today - back);
    let span = |found: &[&Value], from: i64, until: i64| {
        let ids: Vec<&str> = unknown
            .iter()
            .filter(|(_, start, end)| *start < until && end.is_none_or(|e| e > from))
            .map(|(id, _, _)| id.as_str())
            .collect();
        totals(found, &ids)
    };
    let times: Vec<(i64, &Value)> = rows
        .iter()
        .map(|r| Some((iso_ms(text(r, "at"))?, r)))
        .collect::<Option<_>>()?;
    let since = |from: i64| {
        let found: Vec<&Value> = times
            .iter()
            .filter(|(at, _)| *at >= from && *at <= now)
            .map(|(_, r)| *r)
            .collect();
        span(&found, from, now)
    };
    let first = day_start(89)?;
    let recent: Vec<(i64, &Value)> = times
        .iter()
        .filter(|(at, _)| *at >= first && *at <= now)
        .copied()
        .collect();
    let mut by_day: Vec<(String, Vec<&Value>)> = Vec::new();
    for (at, row) in &recent {
        let day = crate::local_time::at(*at)?.day();
        match by_day.iter_mut().find(|(d, _)| *d == day) {
            Some((_, bucket)) => bucket.push(row),
            None => by_day.push((day, vec![row])),
        }
    }
    let (_, _, day_of_month, _) = crate::state::civil(today * 86_400_000);
    let month = crate::local_time::midnight(today - (day_of_month - 1))?;
    let periods = json!({
        "today": since(day_start(0)?), "7d": since(day_start(6)?), "30d": since(day_start(29)?),
        "90d": since(first), "month": since(month),
    });
    let mut daily = Vec::new();
    for index in 0..90 {
        let start = day_start(89 - index)?;
        let day = crate::local_time::day_of(today - (89 - index));
        let found: Vec<&Value> = by_day
            .iter()
            .find(|(d, _)| *d == day)
            .map(|(_, f)| f.clone())
            .unwrap_or_default();
        let until = day_start(88 - index)?.min(now);
        daily.push(
            json!({"day": day, "totals": span(&found, start, until), "models": by_model(&found)}),
        );
    }
    let recent_rows: Vec<&Value> = recent.iter().map(|(_, r)| *r).collect();
    let mut agents: Vec<&str> = Vec::new();
    for row in &recent_rows {
        if !agents.contains(&text(row, "agent")) {
            agents.push(text(row, "agent"));
        }
    }
    let agents: Vec<Value> = agents
        .iter()
        .map(|agent| {
            let found: Vec<&Value> = recent_rows
                .iter()
                .copied()
                .filter(|r| text(r, "agent") == *agent)
                .collect();
            json!({"agent": agent, "totals": totals(&found, &[])})
        })
        .collect();
    Some(
        json!({"periods": periods, "daily": daily, "breakdown": by_model(&recent_rows), "agents": agents}),
    )
}

/// `mesa usage [--session]`.
pub fn usage(call: &Call) -> Option<ExitCode> {
    let session = call.values.value("session");
    let listed = list(call, session)?;
    let cell = |v: &Value| {
        v.as_f64()
            .map_or("?".to_owned(), cli_help::js::number_to_string)
    };
    let cells: Vec<Vec<String>> = listed
        .rows
        .iter()
        .map(|r| {
            let t = &r["tokens"];
            vec![
                text(r, "at").to_owned(),
                text(r, "session").to_owned(),
                text(r, "agent").to_owned(),
                r["model"].as_str().unwrap_or("unknown model").to_owned(),
                cell(&t["input"]),
                cell(&t["output"]),
                cell(&t["cacheRead"]),
                cell(&t["cacheWrite"]),
                r["estimatedCostUsd"]
                    .as_f64()
                    .map_or("cost unknown".to_owned(), |c| crate::js_json::usd(c, None)),
            ]
        })
        .collect();
    let refs: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let mut lines = crate::columns::columns(&refs);
    lines.extend(listed.unknown.iter().map(|(s, r)| format!("{s}: {r}")));
    for alert in listed.report["alerts"].as_array()? {
        let period = match text(alert, "period") {
            "month" => "calendar month",
            p => p,
        };
        let usd = crate::js_json::usd(alert["thresholdUsd"].as_f64()?, Some(2));
        lines.push(format!(
            "Known estimated {period} cost reached your {usd} alert. Agents keep running."
        ));
    }
    let text = if lines.is_empty() {
        "no qualified native usage yet".to_owned()
    } else {
        lines.join("\n")
    };
    Some(say_js_data(call.json, &listed.report, &text))
}
