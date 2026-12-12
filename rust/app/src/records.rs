//! Session records as sessions/record/store.ts reads them (`readable`, `get`): `<id>.json` in the
//! profile's sessions folder, parsed by SessionRecordSchema (record.ts) through schema.rs, its
//! unknown top-level keys stripped. A record this port is not sure of (one the schema refuses
//! here, a file serde_json and JSON.parse could read apart, a link) is `None`, for the original.

use std::path::Path;

use serde_json::{Map, Value};

use crate::schema::*;

const SAFE: f64 = 9_007_199_254_740_991.0;
const SESSION_STATES: &[&str] = &[
    "working",
    "waiting-permission",
    "waiting-question",
    "idle",
    "done",
    "failed",
    "queued",
    "stopped",
];
const SOURCES: &[&str] = &[
    "hook",
    "listing",
    "tmux",
    "tmux-hook",
    "adapter",
    "mesa",
    "jev",
    "clef",
];
const ITEM_SOURCES: &[&str] = &[
    "jira",
    "confluence",
    "notion",
    "clickup",
    "linear",
    "github",
    "web",
];
/// sessions/record/general.ts `GENERAL_PROJECT`.
pub const GENERAL_PROJECT: &str = "__mesa_general__";

fn short(s: &str) -> bool {
    s.len() == 8
        && s.bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

fn hex(s: &str, lens: std::ops::RangeInclusive<usize>) -> bool {
    lens.contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn ulid(s: &str) -> bool {
    s.len() == 26
        && s.starts_with(|c: char| ('0'..='7').contains(&c))
        && s.chars()
            .all(|c| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(c))
}

fn worktree() -> S {
    obj(vec![
        ("path", text()),
        ("branch", text()),
        ("base", opt(text())),
    ])
}

/// `SessionRecordFields`, but `events`, `finalReply`, `pending.with` and `additional`, which
/// `rules` and `event` check.
fn fields() -> Vec<(&'static str, S)> {
    let o = |s: S| opt(s);
    let only = |v: Value| opt(Only(v));
    vec![
        ("id", Matches(short)),
        ("kind", Enum(&["interactive", "run", "terminal"])),
        ("project", text()),
        (
            "agent",
            Enum(&["claude", "codex", "antigravity", "terminal"]),
        ),
        ("mode", only("plan".into())),
        ("model", o(text())),
        ("effort", o(text())),
        ("backgroundId", o(Matches(|s| hex(s, 8..=8)))),
        ("background", only(true.into())),
        ("agentSessionId", o(text())),
        ("view", o(Enum(&["terminal", "structured"]))),
        ("goal", o(text())),
        ("brief", only(true.into())),
        ("task", o(text())),
        (
            "automation",
            o(obj(vec![
                (
                    "rule",
                    Text {
                        trim: false,
                        min: 1,
                        max: 80,
                    },
                ),
                ("run", Matches(ulid)),
            ])),
        ),
        ("parent", o(Matches(short))),
        ("about", o(Matches(short))),
        ("runFailure", o(text())),
        (
            "capture",
            o(obj(vec![
                ("run", o(Matches(short))),
                ("at", Time),
                ("state", Enum(&["running", "done", "failed"])),
                ("notes", o(list(text()))),
                ("receipt", o(text())),
                ("reason", o(text())),
                ("through", o(Time)),
                ("upTo", o(Time)),
            ])),
        ),
        ("after", o(Matches(short))),
        (
            "pending",
            o(obj(vec![
                ("branch", o(text())),
                ("base", o(text())),
                ("with", o(list(text()))),
                ("claimedAt", o(Time)),
            ])),
        ),
        ("name", o(text())),
        ("agentName", o(text())),
        ("nameAsked", o(text())),
        ("gitBranch", o(text())),
        ("unread", only(true.into())),
        ("seenAt", o(Time)),
        (
            "workflowStatus",
            o(Enum(&["todo", "in-progress", "review", "done"])),
        ),
        ("progress", o(obj(vec![("text", text()), ("at", Time)]))),
        ("adopted", only(true.into())),
        ("vaultMounted", only(true.into())),
        ("decisionsMounted", only(true.into())),
        ("cwd", o(text())),
        ("worktree", o(worktree())),
        ("setupSession", o(text())),
        ("setupWindow", o(text())),
        (
            "additional",
            o(list(obj(vec![
                ("project", text()),
                ("worktree", worktree()),
            ]))),
        ),
        (
            "tmux",
            obj(vec![
                ("socket", text()),
                ("session", text()),
                ("window", text()),
            ]),
        ),
        ("startedAt", Time),
        ("endedAt", o(Time)),
        ("archivedAt", o(Time)),
        (
            "lastState",
            obj(vec![
                ("state", Enum(SESSION_STATES)),
                ("confidence", num(0.0, 1.0)),
                ("at", Time),
                ("source", Enum(SOURCES)),
                ("basis", o(text())),
            ]),
        ),
        ("lastOutput", o(text())),
        (
            "browserSelection",
            o(obj(vec![
                ("source", Matches(|s| hex(s, 64..=64))),
                ("revision", Matches(|s| hex(s, 64..=64))),
                ("ownerPid", int(1.0, SAFE)),
                ("ownerSocket", o(text())),
            ])),
        ),
        (
            "context",
            o(obj(vec![
                ("used", num(0.0, f64::INFINITY)),
                ("window", int(1.0, SAFE)),
                ("at", Time),
                ("source", Only("transcript".into())),
                ("model", o(text())),
                ("effort", o(text())),
            ])),
        ),
        (
            "from",
            o(obj(vec![
                ("source", Enum(ITEM_SOURCES)),
                ("id", text()),
                ("title", o(text())),
            ])),
        ),
        (
            "review",
            o(obj(vec![
                ("pr", int(1.0, SAFE)),
                ("round", int(1.0, SAFE)),
                ("mode", Enum(&["drafts", "post"])),
                ("head", Matches(|s| hex(s, 40..=64))),
            ])),
        ),
        ("handoffFrom", o(Matches(short))),
        ("resumedFrom", o(text())),
        ("resumedBy", o(text())),
        ("sleeping", o(obj(vec![("at", text())]))),
        ("switching", o(obj(vec![("at", text())]))),
    ]
}

/// One entry of `events`, by its `type`.
fn event(e: &Value) -> bool {
    let at = || ("at", Time);
    let shape = match e.get("type").and_then(Value::as_str) {
        Some("send") => vec![
            at(),
            ("chars", num(f64::MIN, f64::MAX)),
            ("from", opt(Matches(short))),
        ],
        Some("exited") => vec![
            at(),
            ("status", opt(int(-SAFE, SAFE))),
            ("signal", opt(text())),
        ],
        Some("sent") => vec![
            at(),
            ("chars", num(f64::MIN, f64::MAX)),
            ("to", Matches(short)),
        ],
        Some("review") => {
            let h = || Matches(|s| hex(s, 64..=64));
            vec![
                at(),
                ("id", h()),
                ("source", h()),
                ("revision", h()),
                ("passage", text()),
                ("comment", text()),
                (
                    "kind",
                    opt(Enum(&["response", "change", "browser", "notes"])),
                ),
                ("notes", opt(list(text()))),
                ("path", opt(text())),
                ("baseKind", opt(Enum(&["HEAD", "index"]))),
                ("base", opt(text())),
                ("staged", opt(Bool)),
                ("url", opt(text())),
                ("selector", opt(text())),
                (
                    "status",
                    Enum(&["pending", "delivered", "failed", "uncertain"]),
                ),
                ("reason", opt(text())),
            ]
        }
        Some("woke") => vec![at()],
        Some("switched") => vec![at(), ("to", Enum(&["terminal", "structured"]))],
        Some("handoff") => vec![
            at(),
            ("from", opt(Matches(short))),
            ("to", opt(Matches(short))),
            ("note", text()),
        ],
        _ => return false,
    };
    let mut shape = shape;
    shape.push(("type", text()));
    parse(&obj(shape), Some(e)).is_some()
}

/// `SessionRecordSchema` (strip, then `recordRules`): the record with only its known keys, or
/// `None` when it does not pass here.
pub fn parse_record(value: &Value) -> Option<Map<String, Value>> {
    let shape = fields();
    let given = value.as_object()?;
    let mut known = Map::new();
    let mut rest = Map::new();
    for (k, v) in given {
        match k.as_str() {
            "events" | "finalReply" => {
                known.insert(k.clone(), v.clone());
            }
            _ if shape.iter().any(|(name, _)| name == k) => {
                known.insert(k.clone(), v.clone());
                rest.insert(k.clone(), v.clone());
            }
            _ => {}
        }
    }
    parse(&obj(shape), Some(&Value::Object(rest)))?;
    if !known.get("events")?.as_array()?.iter().all(event) {
        return None;
    }
    let reply = obj(vec![("text", text()), ("at", Time)]);
    if let Some(r) = known.get("finalReply").filter(|r| !r.is_null()) {
        parse(&reply, Some(r))?;
    }
    rules(&known).then_some(known)
}

/// `recordRules` and `validAdditional`, with `.min(1)` on `pending.with` and `additional`.
fn rules(r: &Map<String, Value>) -> bool {
    let text = |k: &str| r.get(k).and_then(Value::as_str);
    let truthy = |k: &str| text(k).is_some_and(|s| !s.is_empty());
    let has = |k: &str| r.contains_key(k);
    let agent = text("agent").unwrap_or_default();
    let terminal = agent == "terminal";
    let with_ok = r
        .get("pending")
        .and_then(|p| p.get("with"))
        .is_none_or(|w| w.as_array().is_some_and(|a| !a.is_empty()));
    let additional_ok = match r.get("additional") {
        None => true,
        Some(a) => {
            let projects: Vec<&str> = a
                .as_array()
                .map(|a| a.iter().filter_map(|x| x["project"].as_str()).collect())
                .unwrap_or_default();
            let unique = projects
                .iter()
                .enumerate()
                .all(|(i, p)| !projects[..i].contains(p));
            !projects.is_empty()
                && text("project") != Some(GENERAL_PROJECT)
                && has("worktree")
                && !projects.contains(&text("project").unwrap_or_default())
                && unique
        }
    };
    (text("kind") == Some("terminal")) == terminal
        && (text("kind") != Some("terminal") || (!truthy("agentSessionId") && !truthy("goal")))
        && (text("mode") != Some("plan") || matches!(agent, "claude" | "antigravity"))
        && (!has("background") || agent == "claude")
        && (!has("backgroundId") || has("background"))
        && (text("project") != Some(GENERAL_PROJECT)
            || (text("cwd").is_some_and(|c| c.starts_with('/')) && !has("worktree")))
        && with_ok
        && additional_ok
}

/// One record file: `Some(Some(record))`, `Some(None)` for one the store leaves out (not JSON,
/// or another id inside), `None` for the original.
fn read(file: &Path, id: &str) -> Option<Option<Map<String, Value>>> {
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let Some(value) = crate::state::parse_json(&text)? else {
        return Some(None);
    };
    let record = parse_record(&value)?;
    Some((record["id"] == id).then_some(record))
}

/// `store.readable()`: every record that reads, oldest first by `startedAt`.
pub fn readable(dir: &Path) -> Option<Vec<Map<String, Value>>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        if let Some(id) = name.strip_suffix(".json").filter(|id| short(id))
            && entry.file_type().ok()?.is_file()
        {
            files.push(id.to_owned());
        }
    }
    // readdirSync lists names sorted (libuv's scandir), which ties in startedAt keep.
    files.sort();
    let mut records = Vec::new();
    for id in files {
        if let Some(record) = read(&dir.join(format!("{id}.json")), &id)? {
            records.push(record);
        }
    }
    let at = |r: &Map<String, Value>| r["startedAt"].as_str().unwrap_or_default().to_owned();
    for r in &records {
        crate::collate::locale_cmp(&at(r), "")?;
    }
    records.sort_by(|a, b| {
        crate::collate::locale_cmp(&at(a), &at(b)).unwrap_or(std::cmp::Ordering::Equal)
    });
    Some(records)
}

/// `store.get(id)` for a session id whose file exists: the record, or `None` when it does not
/// read here (core then throws, which is the original's to say).
pub fn get(dir: &Path, id: &str) -> Option<Map<String, Value>> {
    read(&dir.join(format!("{id}.json")), id)?
}

/// A record's keys in SessionRecordFields' order, as zod's parse gives them back (`events` and
/// `finalReply` in their places): a record read from a file another hand wrote shows as core's.
pub fn shaped(r: &Map<String, Value>) -> Map<String, Value> {
    let mut names: Vec<&str> = Vec::new();
    for (name, _) in fields() {
        names.push(name);
        match name {
            "endedAt" => names.push("finalReply"),
            "context" => names.push("events"),
            _ => {}
        }
    }
    names
        .into_iter()
        .filter_map(|k| Some((k.to_owned(), r.get(k)?.clone())))
        .collect()
}

/// labels.ts `sessionLabel`: its name, a review's `Review #12`, its agent's name, else its id.
pub fn label(r: &Map<String, Value>) -> String {
    let text = |k: &str| r.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
    if let Some(name) = text("name") {
        return name.to_owned();
    }
    if let Some(pr) = r.get("review").and_then(|v| v.get("pr")) {
        return format!("Review #{pr}");
    }
    text("agentName")
        .or(text("id"))
        .unwrap_or_default()
        .to_owned()
}

/// general.ts `projectLabel`.
pub fn project_label(project: &str) -> &str {
    if project == GENERAL_PROJECT {
        "General"
    } else {
        project
    }
}

/// `Date.parse` of a `z.iso.datetime()` time, to the millisecond; `None` past it.
pub fn utc_ms(s: &str) -> Option<i64> {
    if !iso_datetime(s) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let fraction = &s[19..s.len() - 1];
    let millis = match fraction.strip_prefix('.') {
        None => 0,
        Some(f) if f.len() <= 3 => format!("{f:0<3}").parse::<i64>().ok()?,
        Some(_) => return None,
    };
    let days = crate::daily::days_from_civil(n(0..4)?, n(5..7)?, n(8..10)?);
    Some(((days * 24 + n(11..13)?) * 60 + n(14..16)?) * 60_000 + n(17..19)? * 1000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn record() -> Value {
        json!({"id": "abcd1234", "kind": "interactive", "project": "p", "agent": "claude",
            "tmux": {"socket": "s", "session": "m", "window": "w"}, "startedAt": "2026-12-01T10:00:00.000Z",
            "lastState": {"state": "idle", "confidence": 1, "at": "2026-12-01T10:00:00.000Z", "source": "hook"},
            "events": [{"type": "send", "at": "2026-12-01T10:01:00.000Z", "chars": 4}], "newer": 1})
    }

    #[test]
    fn records_as_the_schema_reads_them() {
        let r = parse_record(&record()).unwrap();
        assert!(!r.contains_key("newer"));
        let mut bad = record();
        bad["kind"] = json!("terminal");
        assert!(parse_record(&bad).is_none());
        bad = record();
        bad["events"][0]["extra"] = json!(1);
        assert!(parse_record(&bad).is_none());
        bad = record();
        bad["project"] = json!(GENERAL_PROJECT);
        assert!(parse_record(&bad).is_none());
        bad["cwd"] = json!("/x");
        assert!(parse_record(&bad).is_some());
        assert_eq!(utc_ms("1970-01-01T00:01:00.5Z"), Some(60_500));
        assert_eq!(label(&r), "abcd1234");
    }
}
