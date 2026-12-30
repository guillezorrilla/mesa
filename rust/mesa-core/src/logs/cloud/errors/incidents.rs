//! Incidents (logs/incidents.ts): error groups that belong to one failure, linked by what their
//! entries share; and a group's own story from its entries (`groupStats`: counts over the range, its
//! message variants, its facets, facets.ts `facetsOf`).

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::logs::cloud::errors::groups::split_message;
use crate::logs::cloud::query as q;
use crate::logs::cloud::since;
use crate::shared::formats::schema::is_js_space;

const LINK_THRESHOLD: f64 = 0.4;
const BROAD: [&str; 10] = [
    "env",
    "environment",
    "level",
    "severity",
    "region",
    "zone",
    "cluster",
    "namespace",
    "logger",
    "thread",
];
const COUNT_BUCKETS: usize = 6;
const COUNT_EVENTS: usize = 10;
const CORRELATION: f64 = 0.8;

/// Each value with its count, in the order first seen, as a JS Map counts them.
#[derive(Default)]
struct Counted {
    order: Vec<String>,
    counts: HashMap<String, usize>,
}

impl Counted {
    fn add(&mut self, value: &str) {
        match self.counts.get_mut(value) {
            Some(n) => *n += 1,
            None => {
                self.order.push(value.to_owned());
                self.counts.insert(value.to_owned(), 1);
            }
        }
    }

    /// Its values, the most first, ties in the order first seen.
    fn most(&self) -> Vec<(&String, usize)> {
        let mut all: Vec<(&String, usize)> =
            self.order.iter().map(|v| (v, self.counts[v])).collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.1));
        all
    }
}

fn time(entry: &Value) -> Option<i64> {
    since::date_parse(entry["time"].as_str().unwrap_or_default())
}

/// incidents.ts `perMinute`.
fn per_minute(entries: &[Value], from: i64, to: i64) -> Vec<usize> {
    let n = (((to - from) as f64 / 60_000.0).ceil()).max(1.0) as usize;
    let mut buckets = vec![0; n];
    for entry in entries {
        if let Some(t) = time(entry) {
            let at = ((t - from) as f64 / 60_000.0).floor();
            if at >= 0.0 && (at as usize) < n {
                buckets[at as usize] += 1;
            }
        }
    }
    buckets
}

/// incidents.ts `groupStats`: 24 counts over the range, the top 5 message variants, the facets.
/// Entries are cloud_entry's: their message and field values are strings.
pub fn group_stats(entries: &[Value], from: i64, to: i64) -> Value {
    let width = (to - from) as f64 / 24.0;
    let mut spark = [0u64; 24];
    for entry in entries {
        if let Some(t) = time(entry) {
            let at = ((t - from) as f64 / width).floor();
            if (0.0..24.0).contains(&at) {
                spark[at as usize] += 1;
            }
        }
    }
    let mut variants = Counted::default();
    let mut firsts: HashMap<String, String> = HashMap::new();
    for entry in entries {
        let head = split_message(entry["message"].as_str().unwrap_or_default()).0;
        let key = crate::logs::normalize::strict(head);
        firsts.entry(key.clone()).or_insert_with(|| head.to_owned());
        variants.add(&key);
    }
    let variants: Vec<Value> = variants
        .most()
        .into_iter()
        .take(5)
        .map(|(key, count)| json!({"message": firsts[key], "count": count}))
        .collect();
    json!({"spark": spark, "variants": variants, "facets": facets(entries)})
}

/// facets.ts `facetsOf(entries, 6, 5)`.
fn facets(entries: &[Value]) -> Vec<Value> {
    let mut keys: Vec<String> = Vec::new();
    let mut by_key: HashMap<String, Counted> = HashMap::new();
    for entry in entries {
        for (key, value) in entry["fields"].as_object().into_iter().flatten() {
            if !by_key.contains_key(key) {
                keys.push(key.clone());
            }
            by_key
                .entry(key.clone())
                .or_default()
                .add(value.as_str().unwrap_or_default());
        }
    }
    let mut fields: Vec<(&String, usize)> = keys
        .iter()
        .map(|k| (k, by_key[k].counts.values().sum()))
        .collect();
    fields.sort_by_key(|a| std::cmp::Reverse(a.1));
    fields
        .into_iter()
        .take(6)
        .map(|(key, _)| {
            let values: Vec<Value> = by_key[key]
                .most()
                .into_iter()
                .take(5)
                .map(|(value, count)| json!({"value": value, "count": count}))
                .collect();
            json!({"key": key, "values": values})
        })
        .collect()
}

fn lower_at(s: &[char], at: usize, word: &str) -> bool {
    let n = word.chars().count();
    at + n <= s.len()
        && s[at..at + n]
            .iter()
            .map(char::to_ascii_lowercase)
            .eq(word.chars())
}

/// tokens.ts `requestIds`: what `REQUEST` captures, match after match.
pub(crate) fn request_ids(message: &str) -> Vec<String> {
    let s: Vec<char> = message.chars().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while i < s.len() {
        match request_at(&s, i) {
            Some((end, id)) => {
                found.push(id);
                i = end;
            }
            None => i += 1,
        }
    }
    found
}

/// Where each spelling of `(?:req(?:uest)?[-_]?id|trace[-_]?id|x-request-id|correlation[-_]?id)` ends
/// at `i`, in the order the regex tries them.
fn names_at(s: &[char], i: usize) -> Vec<usize> {
    let mut ends = Vec::new();
    let sep = |at: usize| {
        [
            s.get(at)
                .is_some_and(|c| *c == '-' || *c == '_')
                .then_some(at + 1),
            Some(at),
        ]
    };
    let id = |at: Option<usize>, ends: &mut Vec<usize>| {
        if let Some(at) = at
            && lower_at(s, at, "id")
        {
            ends.push(at + 2);
        }
    };
    if lower_at(s, i, "req") {
        let long = lower_at(s, i + 3, "uest").then_some(i + 7);
        for at in [long, Some(i + 3)].into_iter().flatten() {
            for after in sep(at) {
                id(after, &mut ends);
            }
        }
    }
    if lower_at(s, i, "trace") {
        for after in sep(i + 5) {
            id(after, &mut ends);
        }
    }
    if lower_at(s, i, "x-request-id") {
        ends.push(i + 12);
    }
    if lower_at(s, i, "correlation") {
        for after in sep(i + 11) {
            id(after, &mut ends);
        }
    }
    ends
}

/// `REQUEST` at `i`: its end and the id it captures.
fn request_at(s: &[char], i: usize) -> Option<(usize, String)> {
    if !crate::logs::normalize::boundary(s, i) {
        return None;
    }
    let skip = |mut at: usize, f: &dyn Fn(char) -> bool| {
        while s.get(at).is_some_and(|c| f(*c)) {
            at += 1;
        }
        at
    };
    let quote = |c: char| c == '"' || c == '\'';
    for end in names_at(s, i) {
        let mut at = end + usize::from(s.get(end).is_some_and(|c| quote(*c)));
        at = skip(at, &|c| is_js_space(c));
        if !s.get(at).is_some_and(|c| *c == '=' || *c == ':') {
            continue;
        }
        at = skip(at + 1, &|c| is_js_space(c));
        at += usize::from(s.get(at).is_some_and(|c| quote(*c)));
        if !s.get(at).is_some_and(char::is_ascii_alphanumeric) {
            continue;
        }
        let stop = skip(at + 1, &|c| {
            crate::logs::normalize::word(c) || c == '.' || c == '-'
        });
        if stop - at >= 3 {
            return Some((stop, s[at..stop].iter().collect()));
        }
    }
    None
}

/// incidents.ts `GATEWAY`: `/\b50[234]\b|bad gateway|gateway time-?out|upstream/i`.
fn gateway(text: &str) -> bool {
    let s: Vec<char> = text.chars().collect();
    (0..s.len()).any(|i| {
        let code = s[i] == '5'
            && s.get(i + 1) == Some(&'0')
            && s.get(i + 2).is_some_and(|c| matches!(c, '2'..='4'))
            && crate::logs::normalize::boundary(&s, i)
            && crate::logs::normalize::boundary(&s, i + 3);
        code || [
            "bad gateway",
            "gateway time-out",
            "gateway timeout",
            "upstream",
        ]
        .iter()
        .any(|w| lower_at(&s, i, w))
    })
}

/// What linking reads of one group.
struct Index<'a> {
    key: &'a str,
    entries: &'a [Value],
    traces: HashSet<String>,
    requests: HashSet<String>,
    /// Each context pair with the share of entries that carry it, in the order first seen.
    shares: Vec<(String, f64)>,
    minutes: Vec<usize>,
    first: String,
}

/// An incident's group: its key, message, services and entries.
pub struct Linked<'a> {
    pub key: String,
    pub message: &'a str,
    pub services: &'a [Value],
    pub entries: &'a [Value],
}

fn index_of<'a>(group: &'a Linked, from: i64, to: i64) -> Index<'a> {
    let mut traces = HashSet::new();
    let mut requests = HashSet::new();
    let mut pairs = Counted::default();
    let mut first = String::new();
    let mut first_at = None;
    for e in group.entries {
        if let Some(trace) = e["trace"].as_str().filter(|t| !t.is_empty()) {
            let id = trace.rsplit('/').next().unwrap_or(trace);
            if !id.is_empty() {
                traces.insert(id.to_owned());
            }
        }
        requests.extend(request_ids(e["message"].as_str().unwrap_or_default()));
        let mut own: Vec<String> = Vec::new();
        for (key, value) in e["fields"].as_object().into_iter().flatten() {
            let pair = format!("{key}={}", value.as_str().unwrap_or_default());
            if !BROAD.contains(&key.to_lowercase().as_str()) && !own.contains(&pair) {
                own.push(pair);
            }
        }
        for pair in &own {
            pairs.add(pair);
        }
        let t = e["time"].as_str().unwrap_or_default();
        let at = since::date_parse(t);
        if first.is_empty() || matches!((at, first_at), (Some(a), Some(b)) if a < b) {
            first = t.to_owned();
            first_at = at;
        }
    }
    let n = group.entries.len().max(1) as f64;
    let shares = pairs
        .order
        .iter()
        .map(|p| (p.clone(), pairs.counts[p] as f64 / n))
        .collect();
    Index {
        key: &group.key,
        entries: group.entries,
        traces,
        requests,
        shares,
        minutes: per_minute(group.entries, from, to),
        first,
    }
}

/// incidents.ts `correlation`: Pearson's r, 0 when either series is flat.
fn correlation(a: &[usize], b: &[usize]) -> f64 {
    let mean = |xs: &[usize]| xs.iter().fold(0.0, |s, x| s + *x as f64) / xs.len() as f64;
    let (ma, mb) = (mean(a), mean(b));
    let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
    for (i, x) in a.iter().enumerate() {
        let (x, y) = (*x as f64, b.get(i).copied().unwrap_or(0) as f64);
        num += (x - ma) * (y - mb);
        da += (x - ma) * (x - ma);
        db += (y - mb) * (y - mb);
    }
    if da != 0.0 && db != 0.0 {
        num / (da * db).sqrt()
    } else {
        0.0
    }
}

/// JS `Math.round(x * 100) / 100`.
fn hundredths(x: f64) -> f64 {
    let y = x * 100.0;
    let f = y.floor();
    (if y - f >= 0.5 { f + 1.0 } else { f }) / 100.0
}

/// incidents.ts `linksBetween`.
fn links_between(
    a: &Index,
    b: &Index,
    carriers: &HashMap<String, usize>,
    groups: usize,
) -> Vec<(Value, f64)> {
    let mut links = Vec::new();
    let mut add = |reason: &str, detail: String, strength: f64| {
        let strength = hundredths(strength);
        let link = json!({"from": a.key, "to": b.key, "reason": reason, "detail": detail, "strength": crate::shared::formats::js_json::number(strength)});
        links.push((link, strength));
    };
    let traces = a.traces.iter().filter(|t| b.traces.contains(*t)).count();
    if traces > 0 {
        add("trace", traces.to_string(), 0.9);
    }
    let requests = a
        .requests
        .iter()
        .filter(|t| b.requests.contains(*t))
        .count();
    if requests > 0 {
        add("request", requests.to_string(), 0.85);
    }
    let others = groups as f64 - 2.0;
    for (pair, share) in &a.shares {
        let other = b
            .shares
            .iter()
            .find(|(p, _)| p == pair)
            .map_or(0.0, |(_, s)| *s);
        if *share < 0.5 || other < 0.5 {
            continue;
        }
        let rest = carriers.get(pair).copied().unwrap_or(0) as f64 - 2.0;
        if others > 0.0 && rest / others > 0.5 {
            continue;
        }
        let key = pair.split('=').next().unwrap_or("");
        if key.to_lowercase() == "revision" {
            add(
                "revision",
                pair[pair.find('=').map_or(0, |at| at + 1)..].to_owned(),
                0.45,
            );
        } else {
            add("context", pair.clone(), 0.5 + 0.2 * share.min(other));
        }
    }
    let busy = |g: &Index| {
        g.minutes.iter().filter(|n| **n > 0).count() >= COUNT_BUCKETS
            && g.entries.len() >= COUNT_EVENTS
    };
    let r = if busy(a) && busy(b) {
        correlation(&a.minutes, &b.minutes)
    } else {
        0.0
    };
    if r >= CORRELATION {
        let busy: Vec<usize> = (0..a.minutes.len())
            .filter(|i| a.minutes[*i] > 0 || b.minutes.get(*i).is_some_and(|n| *n > 0))
            .collect();
        let span = busy.last().map_or(0, |last| last - busy[0] + 1);
        add(
            "counts",
            format!(
                "r {} over {span} minutes",
                crate::shared::formats::js_json::to_fixed(r, 2)
            ),
            0.7 * r,
        );
    }
    links
}

/// incidents.ts `incidentsOf`: groups whose links reach LINK_THRESHOLD join one incident, its origin
/// the earliest group that is no gateway's symptom.
pub fn incidents_of(groups: &[Linked], from: i64, to: i64) -> Vec<Value> {
    let index: Vec<Index> = groups.iter().map(|g| index_of(g, from, to)).collect();
    let mut carriers: HashMap<String, usize> = HashMap::new();
    for own in &index {
        for (pair, share) in &own.shares {
            if *share >= 0.5 {
                *carriers.entry(pair.clone()).or_default() += 1;
            }
        }
    }
    let mut parent: HashMap<String, String> = groups
        .iter()
        .map(|g| (g.key.clone(), g.key.clone()))
        .collect();
    fn root(parent: &mut HashMap<String, String>, key: &str) -> String {
        let up = parent.get(key).cloned().unwrap_or_else(|| key.to_owned());
        if up == key {
            return up;
        }
        let top = root(parent, &up);
        parent.insert(key.to_owned(), top.clone());
        top
    }
    let mut links: Vec<(Value, f64)> = Vec::new();
    for (i, a) in index.iter().enumerate() {
        for b in &index[i + 1..] {
            let found = links_between(a, b, &carriers, groups.len());
            let joined = found.iter().any(|(_, s)| *s >= LINK_THRESHOLD);
            links.extend(found);
            if joined {
                let (ra, rb) = (root(&mut parent, a.key), root(&mut parent, b.key));
                parent.insert(ra, rb);
            }
        }
    }
    let mut by_root: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, member) in index.iter().enumerate() {
        let top = root(&mut parent, member.key);
        match by_root.iter_mut().find(|(r, _)| *r == top) {
            Some((_, list)) => list.push(i),
            None => by_root.push((top, vec![i])),
        }
    }
    let mut incidents = Vec::new();
    for (_, members) in by_root.into_iter().filter(|(_, m)| m.len() > 1) {
        let keys: HashSet<&str> = members.iter().map(|i| index[*i].key).collect();
        let mut by_time: Vec<(Option<i64>, usize)> = members
            .iter()
            .map(|i| (since::date_parse(&index[*i].first), *i))
            .collect();
        q::sort_by_time(&mut by_time, false);
        let origin = by_time
            .iter()
            .find(|(_, i)| !gateway(split_message(groups[*i].message).0))
            .unwrap_or(&by_time[0])
            .1;
        let mut services: Vec<&Value> = Vec::new();
        for i in &members {
            for s in groups[*i].services {
                if !services.contains(&s) {
                    services.push(s);
                }
            }
        }
        let kept: Vec<&Value> = links
            .iter()
            .filter(|(l, s)| {
                keys.contains(l["from"].as_str().unwrap_or(""))
                    && keys.contains(l["to"].as_str().unwrap_or(""))
                    && *s >= LINK_THRESHOLD
            })
            .map(|(l, _)| l)
            .collect();
        incidents.push(json!({
            "id": format!("incident:{}", index[origin].key),
            "groups": by_time.iter().map(|(_, i)| index[*i].key).collect::<Vec<_>>(),
            "origin": index[origin].key,
            "started": index[by_time[0].1].first,
            "services": services,
            "links": kept,
        }));
    }
    incidents
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_gateways_and_rounding() {
        assert_eq!(
            request_ids("reqId=7f3a x request_id: 'abc-1' traceId=\"zz9\" X-Request-Id: q1"),
            ["7f3a", "abc-1", "zz9"]
        );
        assert_eq!(
            request_ids("requestid = abcd correlation-id:xyz"),
            ["abcd", "xyz"]
        );
        assert!(
            gateway("GET /x 502 bad") && gateway("Upstream gone") && gateway("Gateway Time-out")
        );
        assert!(!gateway("5023 a") && !gateway("x502"));
        assert_eq!(hundredths(0.85), 0.85);
        assert_eq!(correlation(&[1, 2, 3], &[2, 4, 6]), 1.0);
    }
}
