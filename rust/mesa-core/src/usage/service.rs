//! `mesa usage`: usage/service.ts `usageService(ctx).list`. Each readable session record's native
//! ids (its record's, its sources', its hook events', usage/sources.ts), each one's transcript read
//! again only when it changed (usage/readers.rs), the readings in its window merged into the
//! profile's ledger (usage/store.ts, written as changeJson writes it), priced
//! (usage/pricing.rs) and summed by local day and period (usage/summary.ts). The ledger is
//! written only when something new was read, over what another process added meanwhile.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, say_rows};
use crate::shared::formats::js_json::number;
use crate::usage::ledger::Row;

/// What `list` gives its callers: the report, its unknowns, and the records it read.
pub struct Listed {
    /// The report without its rows.
    pub report: Value,
    pub rows: Vec<Row>,
    pub unknown: Vec<(String, String)>,
    pub records: Vec<Value>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// Pushes `id` when it is new: a JS Set's insertion order.
fn add(set: &mut Vec<String>, id: &str) {
    if !set.iter().any(|x| x == id) {
        set.push(id.to_owned());
    }
}

/// `stat.mtimeMs`: seconds and nanoseconds as Node sums them.
pub(crate) fn mtime_ms(meta: &std::fs::Metadata) -> Option<f64> {
    let since = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(since.as_secs() as f64 * 1e3 + f64::from(since.subsec_nanos()) / 1e6)
}

/// The profile's `usage` settings; null with no config.
fn settings(call: &Call) -> Option<Value> {
    let config_file = PathBuf::from(crate::profile::context::path_of(call, "config"));
    Some(match config_file.exists() {
        true => crate::profile::config::load(&config_file)??["usage"].clone(),
        false => Value::Null,
    })
}

/// `rows` with what each cost by today's prices.
fn priced(settings: &Value, mut rows: Vec<Row>) -> Option<Vec<Row>> {
    let pricing = crate::usage::pricing::Pricing::new(settings["prices"].as_object())?;
    for row in &mut rows {
        let (version, cost) = pricing.price(row.model.as_deref(), row.tier.as_deref(), &row.tokens);
        row.price_version = version;
        row.estimated_cost_usd = cost;
    }
    Some(rows)
}

/// The readings from `since` on that the ledger has now, priced: a look reads no transcript, takes no
/// lock and writes nothing, so they are as old as the last `list` (serve/upkeep.rs runs one).
pub(crate) fn kept(call: &Call, since: i64) -> Option<Vec<Row>> {
    let file = crate::profile::context::path_of(call, "usage");
    let rows = crate::usage::recent::rows(Path::new(&file), since)?;
    priced(&settings(call)?, rows)
}

/// `list(session)`: the synced report, its ledger written. `None` for the original.
pub fn list(call: &Call, session: Option<&str>) -> Option<Listed> {
    let usage_config = settings(call)?;
    let ledger_file = PathBuf::from(crate::profile::context::path_of(call, "usage"));
    let read = crate::usage::ledger::read(&ledger_file)?;
    let cached = &read.0;
    let sessions = PathBuf::from(crate::profile::context::path_of(call, "sessions"));
    let events = PathBuf::from(crate::profile::context::path_of(call, "events"));
    let (records, _) = crate::sessions::record::store::scan(&sessions)?;
    let records: Vec<Value> = records.into_iter().map(Value::Object).collect();
    let mut fresh: Vec<Row> = Vec::new();
    let who = crate::audit::who::now();
    let mut unknown: Vec<(String, String)> = Vec::new();
    let mut scanned = Map::new();
    let mut scanned_hooks = Map::new();
    for record in &records {
        let id = text(record, "id");
        let agent = text(record, "agent");
        if session.is_some_and(|s| s != id) || agent == "terminal" {
            continue;
        }
        let previous: Vec<String> = cached
            .sources
            .values()
            .filter(|s| s["session"] == id)
            .map(|s| text(s, "nativeSessionId").to_owned())
            .collect();
        let (native_ids, hook, lost) =
            native_ids(&events, record, cached.hooks.get(id), &previous)?;
        scanned_hooks.insert(id.to_owned(), hook);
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
                None => crate::usage::readers::transcript(agent, native)?,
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
            let files = crate::usage::readers::files(agent, &file)?;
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
            let readings = match crate::usage::readers::read(agent, &files, id, native) {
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
            for mut reading in readings {
                if within(crate::shared::formats::schema::iso_ms(&reading.at)?) {
                    (reading.org, reading.person) = (who.org.clone(), who.person.clone());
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
    let mut rows =
        crate::usage::ledger::refresh(&ledger_file, read, fresh, scanned, &scanned_hooks)?.rows;
    rows.retain(|r| session.is_none_or(|s| r.session == s));
    let rows = priced(&usage_config, rows)?;
    let now = crate::shared::state::now_ms();
    let unknown_records: Vec<(String, i64, Option<i64>)> = records
        .iter()
        .filter(|r| unknown.iter().any(|(s, _)| s == text(r, "id")))
        .map(|r| {
            Some((
                text(r, "id").to_owned(),
                crate::shared::formats::schema::iso_ms(text(r, "startedAt"))?,
                match r.get("endedAt") {
                    None => None,
                    Some(e) => Some(crate::shared::formats::schema::iso_ms(e.as_str()?)?),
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
    let mut report = Map::new();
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

/// usage/sources.ts `sessionNativeIds`: the record's own native id, `previous`, then those its
/// hook events name past the stamp `hook`; the new stamp, and whether an identity was lost.
pub(crate) fn native_ids(
    events: &Path,
    record: &Value,
    hook: Option<&Value>,
    previous: &[String],
) -> Option<(Vec<String>, Value, bool)> {
    let (id, agent) = (text(record, "id"), text(record, "agent"));
    let list = |k: &str| -> Vec<String> {
        hook.and_then(|h| h[k].as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    let (mut discovered, mut changed) = (list("nativeIds"), list("changedIds"));
    let offset = hook.and_then(|h| h["offset"].as_f64()).unwrap_or(0.0) as u64;
    let (found, offset) = crate::hooks::events::scan(events, id, offset)?;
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
    for p in previous.iter().chain(&discovered) {
        add(&mut native_ids, p);
    }
    let lost = changed.iter().any(|c| !native_ids.contains(c));
    let stamp = json!({"offset": offset, "nativeIds": discovered, "changedIds": changed});
    Some((native_ids, stamp, lost))
}

/// usage/sources.ts `sessionWindow`: from its start until it ended or was resumed. `Ok(Err)` when
/// its resumer's record does not read (store.find throws).
#[allow(clippy::type_complexity)]
pub(crate) fn window(
    sessions: &Path,
    record: &Value,
) -> Option<Result<Box<dyn Fn(i64) -> bool>, ()>> {
    let resumed = match record["resumedBy"].as_str().filter(|s| !s.is_empty()) {
        None => None,
        Some(by) => match crate::sessions::record::store::find(sessions, by)? {
            Err(()) => return Some(Err(())),
            Ok(found) => found.map(|r| r["startedAt"].as_str().unwrap_or_default().to_owned()),
        },
    };
    let mut ends: Vec<String> = [record["endedAt"].as_str().map(str::to_owned), resumed]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect();
    ends.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let start = crate::shared::formats::schema::iso_ms(text(record, "startedAt"))?;
    let until = match ends.first() {
        None => None,
        Some(u) => Some(crate::shared::formats::schema::iso_ms(u)?),
    };
    Some(Ok(Box::new(move |at| {
        at >= start && until.is_none_or(|u| at < u)
    })))
}

/// usage/summary.ts `usageTotals`: each field summed over the rows that know it, in their order;
/// null only when none does and some session is left out.
pub fn totals(rows: &[&Row], unknown: &[&str]) -> Value {
    let mut excluded: Vec<&str> = Vec::new();
    for id in unknown.iter().copied().chain(
        rows.iter()
            .filter(|r| r.estimated_cost_usd.is_none())
            .map(|r| r.session.as_str()),
    ) {
        if !excluded.contains(&id) {
            excluded.push(id);
        }
    }
    let sum = |read: &dyn Fn(&Row) -> Option<f64>| -> Value {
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
        "input": sum(&|r| r.tokens.input.map(|n| n as f64)),
        "output": sum(&|r| r.tokens.output.map(|n| n as f64)),
        "cacheRead": sum(&|r| r.tokens.cache_read.map(|n| n as f64)),
        "cacheWrite": sum(&|r| r.tokens.cache_write.map(|n| n as f64)),
        "estimatedCostUsd": sum(&|r| r.estimated_cost_usd),
        "excluded": excluded.len(),
    })
}

/// `byModel`: rows split by provider and model, in first-seen order.
pub fn by_model(rows: &[&Row]) -> Value {
    let mut buckets: Vec<((&str, &str), Vec<&Row>)> = Vec::new();
    for row in rows {
        let key = (
            row.agent.as_str(),
            row.model.as_deref().unwrap_or("unknown model"),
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
pub fn summarize(rows: &[Row], now: i64, unknown: &[(String, i64, Option<i64>)]) -> Option<Value> {
    let today = crate::shared::local_time::day_number(now)?;
    let day_start = |back: i64| crate::shared::local_time::midnight(today - back);
    let span = |found: &[&Row], from: i64, until: i64| {
        let ids: Vec<&str> = unknown
            .iter()
            .filter(|(_, start, end)| *start < until && end.is_none_or(|e| e > from))
            .map(|(id, _, _)| id.as_str())
            .collect();
        totals(found, &ids)
    };
    let times: Vec<(i64, &Row)> = rows
        .iter()
        .map(|r| Some((crate::shared::formats::schema::iso_ms(&r.at)?, r)))
        .collect::<Option<_>>()?;
    let since = |from: i64| {
        let found: Vec<&Row> = times
            .iter()
            .filter(|(at, _)| *at >= from && *at <= now)
            .map(|(_, r)| *r)
            .collect();
        span(&found, from, now)
    };
    let first = day_start(89)?;
    let recent: Vec<(i64, &Row)> = times
        .iter()
        .filter(|(at, _)| *at >= first && *at <= now)
        .copied()
        .collect();
    let mut by_day: Vec<(String, Vec<&Row>)> = Vec::new();
    for (at, row) in &recent {
        let day = crate::shared::local_time::at(*at)?.day();
        match by_day.iter_mut().find(|(d, _)| *d == day) {
            Some((_, bucket)) => bucket.push(row),
            None => by_day.push((day, vec![row])),
        }
    }
    let (_, _, day_of_month, _) = crate::shared::state::civil(today * 86_400_000);
    let month = crate::shared::local_time::midnight(today - (day_of_month - 1))?;
    let periods = json!({
        "today": since(day_start(0)?), "7d": since(day_start(6)?), "30d": since(day_start(29)?),
        "90d": since(first), "month": since(month),
    });
    let mut daily = Vec::new();
    for index in 0..90 {
        let start = day_start(89 - index)?;
        let day = crate::shared::local_time::day_of(today - (89 - index));
        let found: Vec<&Row> = by_day
            .iter()
            .find(|(d, _)| *d == day)
            .map(|(_, f)| f.clone())
            .unwrap_or_default();
        let until = day_start(88 - index)?.min(now);
        daily.push(
            json!({"day": day, "totals": span(&found, start, until), "models": by_model(&found)}),
        );
    }
    let recent_rows: Vec<&Row> = recent.iter().map(|(_, r)| *r).collect();
    let mut agents: Vec<&str> = Vec::new();
    for row in &recent_rows {
        if !agents.contains(&row.agent.as_str()) {
            agents.push(row.agent.as_str());
        }
    }
    let agents: Vec<Value> = agents
        .iter()
        .map(|agent| {
            let found: Vec<&Row> = recent_rows
                .iter()
                .copied()
                .filter(|r| r.agent == *agent)
                .collect();
            json!({"agent": agent, "totals": totals(&found, &[])})
        })
        .collect();
    Some(
        json!({"periods": periods, "daily": daily, "breakdown": by_model(&recent_rows), "agents": agents}),
    )
}

/// `mesa usage [--session]`.
/// alert.ts `costAlertText`: the sentence a reached cost alert reads as.
pub fn alert_text(alert: &Value) -> Option<String> {
    let period = match text(alert, "period") {
        "month" => "calendar month",
        p => p,
    };
    let usd = crate::shared::formats::js_json::usd(alert["thresholdUsd"].as_f64()?, Some(2));
    Some(format!(
        "Known estimated {period} cost reached your {usd} alert. Agents keep running."
    ))
}

pub fn usage(call: &Call) -> Option<ExitCode> {
    let session = call.values.value("session");
    let listed = list(call, session)?;
    if call.json {
        return Some(say_rows(&listed.rows, &listed.report));
    }
    let cell = |n: Option<u64>| n.map_or("?".to_owned(), |n| n.to_string());
    let cells: Vec<Vec<String>> = listed
        .rows
        .iter()
        .map(|r| {
            let t = &r.tokens;
            vec![
                r.at.clone(),
                r.session.clone(),
                r.agent.clone(),
                r.model.clone().unwrap_or_else(|| "unknown model".into()),
                cell(t.input),
                cell(t.output),
                cell(t.cache_read),
                cell(t.cache_write),
                r.estimated_cost_usd.map_or("cost unknown".to_owned(), |c| {
                    crate::shared::formats::js_json::usd(c, None)
                }),
            ]
        })
        .collect();
    let refs: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let mut lines = crate::cli::columns::columns(&refs);
    lines.extend(listed.unknown.iter().map(|(s, r)| format!("{s}: {r}")));
    // UsageAlertSchema's threshold is a number, so each alert has its text.
    let alerts = listed.report["alerts"].as_array().into_iter().flatten();
    lines.extend(alerts.filter_map(alert_text));
    let text = if lines.is_empty() {
        "no qualified native usage yet".to_owned()
    } else {
        lines.join("\n")
    };
    Some(say_data(false, &listed.report, &text))
}
