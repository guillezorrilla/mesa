//! Doctor's findings in the profile's inbox (notifications/inbox.ts `recordDoctor`, inbox-items.ts
//! `doctorFindings`, inbox-store.ts `merge`): one notice per fix a hint names, one per other finding,
//! each keeping the time it was first seen. A state file this port does not read as core would
//! goes to the original.

use std::path::Path;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// INBOX_FIXES, each with what its notice says (FIXES).
const FIXES: [(&str, &str, &str); 3] = [
    (
        "hooks install",
        "Session hooks are not enabled",
        "Mesa can't tell when a coding agent needs you or finishes a turn.",
    ),
    (
        "hooks update",
        "Session hooks need an update",
        "Your coding agents run Mesa's older hooks, so sessions can miss its tracking and advice.",
    ),
    (
        "vault init",
        "Vault is not set up",
        "Sessions can't save notes, decisions, or receipts until it is laid out.",
    ),
];

/// `doctorFindings`: the checks not ok, grouped by the fix their hint names.
pub fn findings(checks: &[Value]) -> Option<Vec<Map<String, Value>>> {
    let found: Vec<&Value> = checks.iter().filter(|c| c["status"] != "ok").collect();
    let hint = |c: &Value| c["hint"].as_str().unwrap_or_default().to_string();
    let update = found
        .iter()
        .any(|c| hint(c) == crate::doctor::HOOKS_UPDATE_HINT);
    // key, name, fix, checks
    let mut groups: Vec<(String, String, Option<usize>, Vec<&Value>)> = Vec::new();
    for check in found {
        let named = FIXES
            .iter()
            .position(|(fix, _, _)| hint(check).contains(&format!("`mesa {fix}`")));
        let fix = if named == Some(0) && update {
            Some(1)
        } else {
            named
        };
        let key = match fix {
            Some(i) => FIXES[i].0.to_string(),
            None => format!("check:{}", check["name"].as_str()?),
        };
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(group) => group.3.push(check),
            None => {
                let name = match fix {
                    Some(i) => FIXES[i].1.to_string(),
                    None => check["name"].as_str()?.to_string(),
                };
                groups.push((key, name, fix, vec![check]));
            }
        }
    }
    let mut out = Vec::new();
    for (_, name, fix, checks) in groups {
        let failed = checks.iter().any(|c| c["status"] == "fail");
        let first = checks.first()?;
        let mut finding = Map::new();
        finding.insert("name".into(), json!(name));
        finding.insert("status".into(), json!(if failed { "fail" } else { "warn" }));
        let detail = match fix {
            Some(i) => FIXES[i].2.to_string(),
            None => hint(first),
        };
        finding.insert("detail".into(), json!(detail));
        if let Some(i) = fix {
            finding.insert("fix".into(), json!(FIXES[i].0));
        }
        let keyed = match fix {
            Some(_) => json!([name, failed]),
            None => json!([name, first["status"]]),
        };
        let digest = Sha256::digest(keyed.to_string().as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        finding.insert("fingerprint".into(), json!(hex[..20]));
        out.push(finding);
    }
    Some(out)
}

/// `recordDoctor`: the findings written to the inbox state `file`, under its lock, each keeping the time a
/// finding with its fingerprint was first recorded.
pub fn record(file: &Path, checks: &[Value]) -> Option<()> {
    let findings = findings(checks)?;
    let now = crate::state::now_iso();
    let version = &crate::table::table().version;
    let changed = crate::state::change_json::<(), ()>(file, |current| {
        let next = match current {
            None => Some(fresh(&findings, &now, version)),
            Some(current) => merged(current, &findings, &now, version),
        };
        match next {
            Some(next) => crate::state::Change::Next(next, ()),
            None => crate::state::Change::Original,
        }
    })?;
    changed.ok()
}

/// DoctorFindingSchema's order: at, name, status, fingerprint, detail, fix.
fn entries(findings: &[Map<String, Value>], at: impl Fn(&str) -> String) -> Vec<Value> {
    findings
        .iter()
        .map(|f| {
            let mut entry = Map::new();
            let fingerprint = f["fingerprint"].as_str().unwrap_or_default();
            entry.insert("at".into(), json!(at(fingerprint)));
            for key in ["name", "status", "fingerprint", "detail", "fix"] {
                if let Some(value) = f.get(key) {
                    entry.insert(key.into(), value.clone());
                }
            }
            Value::Object(entry)
        })
        .collect()
}

/// A profile's first inbox: seeVersion's write (this version, no release notices), then doctor's.
fn fresh(findings: &[Map<String, Value>], now: &str, version: &str) -> Value {
    json!({
        "read": [], "cleared": [], "delivered": [], "pushed": [], "items": [], "offsets": {},
        "doctor": entries(findings, |_| now.to_string()), "startedAt": now,
        "seenVersion": version, "releases": [],
    })
}

/// `merge` of the findings into a state this version has seen (InboxStateSchema), for a state whose
/// notices are already merged: in time order, one per session, none repeated within 2 s, and
/// every mark on a notice it keeps. Anything else (a mark on a failed run's notice, which only
/// core reads, a field it would rewrite) is `None`.
fn merged(
    current: &Value,
    findings: &[Map<String, Value>],
    now: &str,
    version: &str,
) -> Option<Value> {
    const KEYS: [&str; 10] = [
        "read",
        "cleared",
        "delivered",
        "pushed",
        "items",
        "offsets",
        "doctor",
        "startedAt",
        "seenVersion",
        "releases",
    ];
    let state = current.as_object()?;
    if !state.keys().all(|k| KEYS.contains(&k.as_str())) || state.get("seenVersion")? != version {
        return None;
    }
    let list = |key: &str| -> Option<Vec<Value>> {
        match state.get(key) {
            None if !matches!(key, "read" | "cleared") => Some(Vec::new()),
            Some(Value::Array(values)) => Some(values.clone()),
            _ => None,
        }
    };
    let items: Vec<Value> = list("items")?
        .iter()
        .map(candidate)
        .collect::<Option<_>>()?;
    let at_of = |v: &Value| iso_ms(v["at"].as_str()?);
    let mut sessions = std::collections::HashSet::new();
    for (i, item) in items.iter().enumerate() {
        let at = at_of(item)?;
        let later = items[i + 1..].iter().map(|o| Some((o, at_of(o)?)));
        for other in later {
            let (other, other_at) = other?;
            if other_at < at
                || (other["fingerprint"] == item["fingerprint"] && other_at - at < 2_000)
            {
                return None;
            }
        }
        if !sessions.insert(item["session"].as_str()?) {
            return None;
        }
    }
    if items.len() > 500 {
        return None;
    }
    let offsets = match state.get("offsets") {
        None => Map::new(),
        Some(Value::Object(offsets)) => offsets.clone(),
        _ => return None,
    };
    // An index-like key would move to the front of a JavaScript object.
    let plain = |k: &String| !(k.bytes().all(|b| b.is_ascii_digit()) && !k.is_empty());
    let exact = |v: &Value| v.as_u64().is_some_and(|n| n < 1 << 53);
    if !offsets.iter().all(|(k, v)| exact(v) && plain(k)) {
        return None;
    }
    let old: Vec<Value> = list("doctor")?;
    let mut seen: Vec<(String, String)> = Vec::new();
    for entry in &old {
        let entry = entry.as_object()?;
        iso_ms(entry.get("at")?.as_str()?)?;
        entry.get("name")?.as_str()?;
        matches!(entry.get("status")?.as_str()?, "warn" | "fail").then_some(())?;
        for key in ["fingerprint", "detail"] {
            if entry.get(key).is_some_and(|v| !v.is_string()) {
                return None;
            }
        }
        if let Some(fix) = entry.get("fix") {
            FIXES.iter().any(|f| fix == f.0).then_some(())?;
        }
        if let Some(fingerprint) = entry.get("fingerprint").and_then(Value::as_str) {
            seen.push((fingerprint.into(), entry["at"].as_str()?.into()));
        }
    }
    let doctor = entries(findings, |fingerprint| {
        seen.iter()
            .find(|(f, _)| f == fingerprint)
            .map_or_else(|| now.to_string(), |(_, at)| at.clone())
    });
    let mut releases = list("releases")?;
    for release in &releases {
        let release = release.as_object()?;
        let keys: Vec<&str> = release.keys().map(String::as_str).collect();
        (keys == ["version", "at"]).then_some(())?;
        release["version"].as_str()?;
        iso_ms(release["at"].as_str()?)?;
    }
    releases = releases.split_off(releases.len().saturating_sub(5));
    let started = match state.get("startedAt") {
        None => now.to_string(),
        Some(at) => {
            iso_ms(at.as_str()?)?;
            at.as_str()?.to_string()
        }
    };
    let mut kept: std::collections::HashSet<String> = items
        .iter()
        .chain(&doctor)
        .map(|v| {
            Some(format!(
                "{}:{}",
                v["at"].as_str()?,
                v["fingerprint"].as_str()?
            ))
        })
        .collect::<Option<_>>()?;
    for release in &releases {
        kept.insert(format!(
            "{}:release:{}",
            release["at"].as_str()?,
            release["version"].as_str()?
        ));
    }
    let mut next = Map::new();
    for key in ["read", "cleared", "delivered", "pushed"] {
        let mut marks: Vec<Value> = Vec::new();
        for mark in list(key)? {
            let id = mark.as_str()?;
            kept.contains(id).then_some(())?;
            if !marks.contains(&mark) {
                marks.push(mark);
            }
        }
        next.insert(key.into(), Value::Array(marks));
    }
    next.insert("items".into(), Value::Array(items));
    next.insert("offsets".into(), Value::Object(offsets));
    next.insert("doctor".into(), Value::Array(doctor));
    next.insert("startedAt".into(), json!(started));
    next.insert("seenVersion".into(), json!(version));
    next.insert("releases".into(), Value::Array(releases));
    Some(Value::Object(next))
}

/// One stored notice as CandidateSchema reads it, its fields in the schema's order.
fn candidate(item: &Value) -> Option<Value> {
    const KEYS: [&str; 9] = [
        "session",
        "at",
        "kind",
        "title",
        "detail",
        "fix",
        "gate",
        "fingerprint",
        "target",
    ];
    const KINDS: [&str; 7] = [
        "input-required",
        "finished",
        "subagent",
        "doctor",
        "automation",
        "release",
        "gate",
    ];
    let item = item.as_object()?;
    if !item.keys().all(|k| KEYS.contains(&k.as_str())) {
        return None;
    }
    for key in ["session", "title", "fingerprint"] {
        item.get(key)?.as_str()?;
    }
    iso_ms(item.get("at")?.as_str()?)?;
    KINDS.contains(&item.get("kind")?.as_str()?).then_some(())?;
    if item.get("detail").is_some_and(|d| !d.is_string()) {
        return None;
    }
    if let Some(fix) = item.get("fix") {
        FIXES.iter().any(|f| fix == f.0).then_some(())?;
    }
    let mut gate = None;
    if let Some(g) = item.get("gate") {
        let g = g.as_object()?;
        if g.len() != 3 || !g.get("options")?.as_array()?.iter().all(Value::is_string) {
            return None;
        }
        let (id, question) = (g.get("id")?.as_str()?, g.get("question")?.as_str()?);
        gate = Some(json!({"id": id, "options": g["options"], "question": question}));
    }
    let target = item.get("target")?.as_object()?;
    let shape: &[&str] = match target.get("kind")?.as_str()? {
        "session" => &["kind", "id", "window"],
        "release" => &["kind", "version"],
        "doctor" | "automations" | "inbox" => &["kind"],
        _ => return None,
    };
    let mut ordered_target = Map::new();
    for key in shape {
        if let Some(value) = target.get(*key) {
            ordered_target.insert((*key).into(), value.clone());
        }
    }
    let required_ok = match target["kind"].as_str()? {
        "session" => {
            target.get("id")?.is_string() && target.get("window").is_none_or(Value::is_string)
        }
        "release" => target.get("version")?.is_string(),
        _ => true,
    };
    if !required_ok || ordered_target.len() != target.len() {
        return None;
    }
    let mut out = Map::new();
    for key in KEYS {
        let value = match key {
            "gate" => gate.clone(),
            "target" => Some(Value::Object(ordered_target.clone())),
            _ => item.get(key).cloned(),
        };
        if let Some(value) = value {
            out.insert(key.into(), value);
        }
    }
    Some(Value::Object(out))
}

/// Epoch ms of a time as `toISOString` writes it (`YYYY-MM-DDTHH:MM:SS.mmmZ`, a real date), which
/// zod's datetime accepts; `None` for any other form, which this port leaves to core.
fn iso_ms(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let shape = b.len() == 24
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'.',
            23 => *c == b'Z',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return None;
    }
    let n = |from: usize, to: usize| text[from..to].parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (h, min, s, ms) = (n(11, 13)?, n(14, 16)?, n(17, 19)?, n(20, 23)?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days_in = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=12).contains(&m)
        || d < 1
        || d > days_in[(m - 1) as usize]
        || h > 23
        || min > 59
        || s > 59
    {
        return None;
    }
    // days_from_civil (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + min) * 60_000 + s * 1000 + ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_times_read_as_date_parse_reads_them() {
        assert_eq!(iso_ms("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(iso_ms("2026-12-12T20:39:15.168Z"), Some(1_797_107_955_168));
        assert!(iso_ms("2024-02-29T00:00:00.000Z").is_some());
        assert_eq!(iso_ms("2026-02-29T00:00:00.000Z"), None);
        assert_eq!(iso_ms("2026-12-12T20:39:15Z"), None);
        let at = "2026-12-12T20:39:15.168Z";
        assert_eq!(crate::state::iso(iso_ms(at).unwrap_or_default()), at);
    }
}
