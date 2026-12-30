//! The entries an Ask names by id, read whole however old they are, with what shares their trace or
//! request and what their service logged just before and after.

use serde_json::{Value, json};

use crate::logs::cloud::entry::{cloud_entry, js_string};
use crate::logs::cloud::errors::groups::folded_message;
use crate::logs::cloud::errors::incidents::request_ids;
use crate::logs::cloud::gcloud::Error;
use crate::logs::cloud::query::{self as q, Query, Read};
use crate::logs::cloud::since::{date_parse, iso, since_time};
use crate::shared::at_once::at_once;

/// The most entries a question is about, and how many of them have what surrounds them read.
pub(super) const MOST: usize = 20;
const SURROUNDED: usize = 3;
/// How many entries are read of one trace or request, of the service before and after, and of the
/// errors of any service then.
const TRACE: u64 = 40;
const BEFORE: u64 = 15;
const AFTER: u64 = 5;
const FAILED: u64 = 10;
/// How long before an entry, and after, another error may belong with it.
const FAILED_MS: (i64, i64) = (60_000, 5_000);
/// How far around an entry its surroundings are looked for.
const SPAN_MS: i64 = 10 * 60_000;
/// How long before an entry the last deploy is looked for.
const DEPLOYED_MS: i64 = 7 * 24 * 60 * 60_000;
/// Where an entry given with no time is looked for: as long as Logging keeps entries by default.
const KEPT: &str = "30d";

/// The payload's values an entry has under names of its own.
const SAID: [&str; 5] = ["severity", "level", "time", "timestamp", "message"];
/// The most characters of one text in a detail.
const LONG: usize = 4000;

/// An entry as `--entry <project>/<id>[@<time>]` names it.
pub(super) struct Named {
    project: String,
    id: String,
    at: Option<i64>,
}

impl Named {
    pub fn parse(text: &str) -> Option<Self> {
        let (project, id) = text
            .split_once('/')
            .filter(|(p, id)| !p.is_empty() && !id.is_empty())?;
        let timed = id
            .rsplit_once('@')
            .and_then(|(id, at)| Some((id, date_parse(at)?)));
        let (id, at) = timed.map_or((id, None), |(id, at)| (id, Some(at)));
        Some(Self {
            project: project.to_owned(),
            id: id.to_owned(),
            at,
        })
    }
}

/// The Logging filter that picks `named` by id.
pub(super) fn ids<'a>(named: impl IntoIterator<Item = &'a Named>) -> String {
    let ids = named
        .into_iter()
        .map(|n| format!("insertId={}", q::quoted(&n.id)));
    ids.collect::<Vec<_>>().join(" OR ")
}

/// The projects of `named`, each once.
pub(super) fn projects(named: &[Named]) -> Vec<String> {
    let mut projects: Vec<String> = named.iter().map(|n| n.project.clone()).collect();
    projects.sort_unstable();
    projects.dedup();
    projects
}

/// A read of everything in `env` of one project between two times.
fn within(env: &Option<String>, project: &str, from: Option<i64>, to: Option<i64>) -> Query {
    Query {
        env: env.clone(),
        projects: Some(vec![project.to_owned()]),
        all: true,
        since: from.and_then(iso).or_else(|| Some(KEPT.into())),
        before: to.and_then(iso),
        ..Query::default()
    }
}

/// `since`, or an hour before the oldest of `asked` when that is earlier, so that the range has them.
pub(super) fn reach(asked: &[Value], since: Option<&str>, now: i64) -> Option<String> {
    let from = since_time(since.unwrap_or("1h"), now).ok();
    let times = asked.iter().filter_map(|e| date_parse(e["time"].as_str()?));
    match (times.min(), from.as_deref().and_then(date_parse)) {
        (Some(oldest), Some(from)) if oldest < from => iso(oldest - 60 * 60_000),
        _ => since.map(str::to_owned),
    }
}

/// Between which times the deploys before `asked` are looked for.
pub(super) fn deployed(asked: &[Value]) -> Option<(String, String)> {
    let times = asked.iter().filter_map(|e| date_parse(e["time"].as_str()?));
    let times: Vec<i64> = times.collect();
    let from = iso(times.iter().min()? - DEPLOYED_MS)?;
    Some((from, iso(times.iter().max()? + 1)?))
}

/// The read of the entries of `project` among `named`.
fn by_id(env: &Option<String>, project: &str, named: &[Named]) -> Query {
    let own: Vec<&Named> = named.iter().filter(|n| n.project == project).collect();
    let times: Option<Vec<i64>> = own.iter().map(|n| n.at).collect();
    let (from, to) = match times {
        Some(times) => (
            times.iter().min().copied(),
            // The end is left out, and a time is kept to its millisecond.
            times.iter().max().map(|at| at + 1),
        ),
        None => (None, None),
    };
    Query {
        filter: Some(ids(own)),
        limit: Some(MOST as u64),
        ..within(env, project, from, to)
    }
}

/// The reads of what surrounds `entry`.
fn around(env: &Option<String>, entry: &Value) -> Vec<Query> {
    let text = |key: &str| entry[key].as_str().filter(|text| !text.is_empty());
    let (Some(project), Some(at)) = (text("project"), text("time").and_then(date_parse)) else {
        return Vec::new();
    };
    let near = || within(env, project, Some(at - SPAN_MS), Some(at + SPAN_MS));
    let mut reads = Vec::new();
    let request = || {
        let written = entry["fields"].as_object().into_iter().flatten();
        let written = written.map(|(key, value)| format!("{key}={}", value.as_str().unwrap_or("")));
        let all: Vec<String> = written.chain(text("message").map(str::to_owned)).collect();
        request_ids(&all.join("\n")).into_iter().next()
    };
    if let Some(trace) = text("trace") {
        reads.push(Query {
            trace: Some(trace.to_owned()),
            limit: Some(TRACE),
            ..near()
        });
    } else if let Some(request) = request() {
        reads.push(Query {
            text: Some(request),
            limit: Some(TRACE),
            ..near()
        });
    }
    if let Some(service) = text("service") {
        let beside = |from, to, limit, oldest_first| Query {
            services: Some(vec![format!("{project}/{service}")]),
            limit: Some(limit),
            oldest_first,
            ..within(env, project, Some(from), Some(to))
        };
        reads.push(beside(at - SPAN_MS, at, BEFORE, false));
        reads.push(beside(at, at + SPAN_MS, AFTER, true));
    }
    reads.push(Query {
        severity: Some("error".into()),
        limit: Some(FAILED),
        ..within(env, project, Some(at - FAILED_MS.0), Some(at + FAILED_MS.1))
    });
    reads
}

/// The reads of what surrounds the first of `asked`, each once.
fn surroundings(env: &Option<String>, asked: &[Value]) -> Vec<Query> {
    // A trace or request is one whichever of its entries leads to it; the rest are by their window.
    let same = |a: &Query, b: &Query| {
        let of = |q: &Query| (q.projects.clone(), q.trace.clone(), q.text.clone());
        let window = |q: &Query| (q.services.clone(), q.since.clone(), q.before.clone());
        let shared = a.trace.is_some() || a.text.is_some();
        of(a) == of(b) && (shared || window(a) == window(b))
    };
    let mut reads: Vec<Query> = Vec::new();
    for query in asked.iter().take(SURROUNDED).flat_map(|e| around(env, e)) {
        if !reads.iter().any(|read| same(read, &query)) {
            reads.push(query);
        }
    }
    reads
}

/// The entries `named`, whole, and what surrounds the first of them, newest first, as one read.
pub(super) fn read(
    gcp: &Value,
    env: &Option<String>,
    named: &[Named],
    now: i64,
) -> Result<(Vec<Value>, Read), Error> {
    let (done, mut warnings) = q::each_project(&projects(named), |project| {
        q::cloud_logs_as(gcp, &by_id(env, project, named), now, |raw, project| {
            let mut entry = cloud_entry(raw, gcp, project);
            if let Some(detail) = detail(raw, &entry) {
                entry["detail"] = detail;
            }
            entry
        })
    })?;
    let mut asked = Vec::new();
    let mut filters = serde_json::Map::new();
    for (project, read) in done {
        filters.extend(read.filters);
        // An id is one of its log's alone, so a time tells two apart.
        asked.extend(read.entries.into_iter().filter(|e| {
            let at = e["time"].as_str().and_then(date_parse);
            named.iter().any(|n| {
                n.project == project && e["id"] == n.id.as_str() && (n.at.is_none() || n.at == at)
            })
        }));
    }
    if asked.is_empty() {
        let mut message =
            "none of these entries were found: they are gone, or in another environment".to_owned();
        for failed in &warnings {
            let text = |key: &str| failed[key].as_str().unwrap_or_default();
            message += &format!("; {} was not read: {}", text("project"), text("message"));
        }
        return Err(("not_found", message, None));
    }
    if asked.len() < named.len() {
        let message = format!(
            "only {} of these {} entries were found",
            asked.len(),
            named.len()
        );
        warnings.push(json!({"project": named[0].project, "message": message}));
    }
    let done = at_once(surroundings(env, &asked).into_iter(), |query| {
        let read = q::cloud_logs(gcp, &query, now);
        (query, read)
    });
    let same = |a: &Value, b: &Value| a["id"] == b["id"] && a["time"] == b["time"];
    let mut entries: Vec<(Option<i64>, Value)> = Vec::new();
    for (query, read) in done {
        match read {
            Ok(read) => {
                warnings.extend(read.warnings);
                for e in read.entries {
                    let known = asked
                        .iter()
                        .chain(entries.iter().map(|(_, e)| e))
                        .any(|k| same(k, &e));
                    if !known {
                        entries.push((e["time"].as_str().and_then(date_parse), e));
                    }
                }
            }
            Err(e) => {
                let project = query.projects.iter().flatten().next();
                let project = project.map(String::as_str).unwrap_or_default();
                warnings.push(q::warning_of(project, &e));
            }
        }
    }
    q::sort_by_time(&mut entries, true);
    let read = Read {
        filters,
        entries: entries.into_iter().map(|(_, e)| e).collect(),
        warnings,
    };
    Ok((asked, read))
}

/// What `entry`, as `cloud_entry` gives it, lacks of `raw`: its request, and the payload's values that are
/// nested, cut or left out, a stack folded.
fn detail(raw: &Value, entry: &Value) -> Option<Value> {
    let message = entry["message"].as_str().unwrap_or_default();
    let said = |key: &str, value: &Value| {
        let text = js_string(value);
        let told = SAID.contains(&key) || entry["fields"][key] == text.as_str();
        value.is_null() || told || (value.is_string() && message.contains(&text))
    };
    let payload = raw["jsonPayload"].as_object().into_iter().flatten();
    let mut detail: serde_json::Map<String, Value> = payload
        .filter(|(key, value)| value.is_object() || value.is_array() || !said(key, value))
        .map(|(key, value)| match value.as_str() {
            Some(text) => (key.clone(), json!(folded_message(text, LONG))),
            None => (key.clone(), value.clone()),
        })
        .collect();
    if let Some(request) = raw.get("httpRequest") {
        detail.insert("httpRequest".into(), request.clone());
    }
    (!detail.is_empty()).then_some(Value::Object(detail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_surrounds_an_entry_is_read_by_trace_else_by_request() {
        let mut entry = json!({"project": "tide-tables-123", "id": "a1", "service": "harbor",
            "time": "2026-12-01T10:00:00.5Z", "trace": "projects/x/traces/t1",
            "message": "failed", "fields": {"requestId": "r-12345678"}});
        let reads = around(&None, &entry);
        assert_eq!(reads.len(), 4);
        assert!(reads[3].severity.is_some() && reads[3].services.is_none());
        assert_eq!(reads[0].trace.as_deref(), Some("projects/x/traces/t1"));
        assert_eq!(reads[1].before.as_deref(), Some("2026-12-01T10:00:00.500Z"));
        assert!(reads[2].oldest_first && reads[2].since == reads[1].before);
        entry["trace"] = Value::Null;
        assert_eq!(around(&None, &entry)[0].text.as_deref(), Some("r-12345678"));
    }

    #[test]
    fn the_range_reaches_an_old_entry() {
        let now = date_parse("2026-12-01T12:00:00Z").unwrap();
        let at = |time: &str| [json!({"time": time})];
        let old = reach(&at("2026-11-30T10:00:00Z"), Some("1d"), now);
        assert_eq!(old.as_deref(), Some("2026-11-30T09:00:00.000Z"));
        assert_eq!(
            reach(&at("2026-12-01T10:00:00Z"), Some("1d"), now).as_deref(),
            Some("1d")
        );
        assert_eq!(reach(&at("2026-12-01T11:30:00Z"), None, now), None);
    }

    #[test]
    fn entries_of_one_trace_share_its_read() {
        let entry = |time: &str, trace: &str| json!({"project": "tide-tables-123", "service": "harbor", "time": time, "trace": trace});
        let first = entry("2026-12-01T10:00:00Z", "t1");
        let reads = |other: Value| surroundings(&None, &[first.clone(), other]).len();
        assert_eq!(reads(first.clone()), 4);
        assert_eq!(reads(entry("2026-12-01T10:00:01Z", "t1")), 7);
        assert_eq!(reads(entry("2026-12-01T10:00:00Z", "t2")), 5);
    }

    #[test]
    fn a_detail_holds_what_the_entry_lacks() {
        let raw = json!({"httpRequest": {"status": 500},
            "jsonPayload": {"who": {"name": "Kim"}, "message": "m", "code": "E1",
                "stack_trace": "TideError: low\n  at moor (src/dock.ts:4:2)"}});
        let entry = json!({"message": "m", "fields": {"code": "E1"}});
        let kept = json!({"httpRequest": {"status": 500}, "who": {"name": "Kim"},
            "stack_trace": "TideError: low\n  at moor (src/dock.ts:4:2)"});
        assert_eq!(detail(&raw, &entry), Some(kept));
        assert_eq!(
            detail(&json!({"jsonPayload": {"message": "m"}}), &entry),
            None
        );
    }
}
