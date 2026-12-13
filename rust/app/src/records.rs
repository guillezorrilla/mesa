//! Session records as sessions/record/store.ts reads them (`scan`, `readable`, `get`, `find`):
//! `<id>.json` in the profile's sessions folder, parsed by SessionRecordSchema (record.ts) through
//! schema.rs, its unknown top-level keys stripped. A file reads, does not (the store leaves it out
//! and Doctor names it), or this port is not sure of it (a file serde_json and JSON.parse could
//! read apart, bytes that are not UTF-8), which is `None`, for the original.

use std::path::Path;

use serde_json::{Map, Value};

use crate::profile::is_session_id;
use crate::receipts::ulid;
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

fn hex(s: &str, lens: std::ops::RangeInclusive<usize>) -> bool {
    lens.contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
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
        ("id", Matches(is_session_id)),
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
        ("parent", o(Matches(is_session_id))),
        ("about", o(Matches(is_session_id))),
        ("runFailure", o(text())),
        (
            "capture",
            o(obj(vec![
                ("run", o(Matches(is_session_id))),
                ("at", Time),
                ("state", Enum(&["running", "done", "failed"])),
                ("notes", o(list(text()))),
                ("receipt", o(text())),
                ("reason", o(text())),
                ("through", o(Time)),
                ("upTo", o(Time)),
            ])),
        ),
        ("after", o(Matches(is_session_id))),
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
                ("at", Matches(iso_offset)),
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
        ("handoffFrom", o(Matches(is_session_id))),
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
            ("from", opt(Matches(is_session_id))),
        ],
        Some("exited") => vec![
            at(),
            ("status", opt(int(-SAFE, SAFE))),
            ("signal", opt(text())),
        ],
        Some("sent") => vec![
            at(),
            ("chars", num(f64::MIN, f64::MAX)),
            ("to", Matches(is_session_id)),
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
            ("from", opt(Matches(is_session_id))),
            ("to", opt(Matches(is_session_id))),
            ("note", text()),
        ],
        _ => return false,
    };
    let mut shape = shape;
    shape.push(("type", text()));
    parse(&obj(shape), Some(e)).is_some()
}

/// `SessionRecordSchema` (strip, then `recordRules`): the record with only its known keys, in the
/// schema's order, or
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
    rules(&known).then(|| shaped(&known))
}

/// A record's keys in SessionRecordFields' order, as zod's parse gives them back (`events` and
/// `finalReply` in their places): a record read from a file another hand wrote shows as core's.
fn shaped(r: &Map<String, Value>) -> Map<String, Value> {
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

/// One record file: `Some(Some(record))`, `Some(None)` for one that does not read (not JSON, the
/// schema refuses it, or another id inside), `None` for the original.
fn read(file: &Path, id: &str) -> Option<Option<Map<String, Value>>> {
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let Some(value) = crate::js_json::parse(&text)? else {
        return Some(None);
    };
    Some(parse_record(&value).filter(|record| record["id"] == id))
}

/// The ids of the record files in `dir` (`RECORD_FILE`, a file, links not followed), sorted as
/// readdirSync lists them (libuv's scandir); none when it is absent, `None` when it does not list.
pub fn ids(dir: &Path) -> Option<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    let mut ids = Vec::new();
    for entry in entries {
        let entry = entry.ok()?;
        // A name that is not UTF-8 reaches node mangled, which RECORD_FILE does not match.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if let Some(id) = name.strip_suffix(".json").filter(|id| is_session_id(id))
            && entry.file_type().ok()?.is_file()
        {
            ids.push(id.to_owned());
        }
    }
    ids.sort();
    Some(ids)
}

/// `store.scan()`: the records that read, oldest first by `startedAt` (ties in listing order),
/// and how many files do not.
pub fn scan(dir: &Path) -> Option<(Vec<Map<String, Value>>, usize)> {
    let mut records = Vec::new();
    let mut unreadable = 0;
    for id in ids(dir)? {
        match read(&dir.join(format!("{id}.json")), &id)? {
            Some(record) => records.push(record),
            None => unreadable += 1,
        }
    }
    let at = |r: &Map<String, Value>| r["startedAt"].as_str().unwrap_or_default().to_owned();
    for r in &records {
        crate::collate::locale_cmp(&at(r), "")?;
    }
    records.sort_by(|a, b| {
        crate::collate::locale_cmp(&at(a), &at(b)).unwrap_or(std::cmp::Ordering::Equal)
    });
    Some((records, unreadable))
}

/// `store.readable()`: every record that reads, oldest first.
pub fn readable(dir: &Path) -> Option<Vec<Map<String, Value>>> {
    Some(scan(dir)?.0)
}

/// `store.get(id)` for a session id whose file exists: the record, or `None` when it does not
/// read here (core then throws, which is the original's to say).
pub fn get(dir: &Path, id: &str) -> Option<Map<String, Value>> {
    read(&dir.join(format!("{id}.json")), id)?
}

/// `store.find(id)`: the record, `Ok(None)` for none (not an id, no file), `Err` when its file
/// does not read (find throws then); `None` when unsure.
pub fn find(dir: &Path, id: &str) -> Option<Result<Option<Map<String, Value>>, ()>> {
    if crate::profile::is_foreign_id(id) || !is_session_id(id) {
        return Some(Ok(None));
    }
    let file = dir.join(format!("{id}.json"));
    if !file.exists() {
        return Some(Ok(None));
    }
    Some(read(&file, id)?.map(Some).ok_or(()))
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

/// `store.create`: a new record under a fresh short id (`shortId`, a ULID's last 8 characters),
/// which `build` may use, written in the schema's order; `None` when the id is taken or the
/// record would not pass.
pub fn create(
    dir: &Path,
    build: impl FnOnce(&str) -> Map<String, Value>,
) -> Option<Map<String, Value>> {
    let ulid = crate::receipt_write::ulid(crate::state::now_ms())?;
    let id = ulid[ulid.len() - 8..].to_ascii_lowercase();
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
        .create(dir)
        .ok()?;
    if dir.join(format!("{id}.json")).exists() {
        return None;
    }
    let mut record = build(&id);
    record.insert("id".into(), Value::String(id));
    record.insert("events".into(), Value::Array(Vec::new()));
    let shaped = parse_record(&Value::Object(record))?;
    write(dir, &shaped)?;
    Some(shaped)
}

/// The store's `write`: `JSON.stringify(record, null, 2)` and a newline, atomically.
pub fn write(dir: &Path, record: &Map<String, Value>) -> Option<()> {
    let id = record.get("id")?.as_str()?;
    let text = format!(
        "{}\n",
        crate::js_json::pretty(&Value::Object(record.clone()))
    );
    crate::state::write_atomic(&dir.join(format!("{id}.json")), text.as_bytes(), 0o666)
}

/// `store.update`: `change` edits the record under its lock (`<id>.json.lock`), which is then written
/// in the schema's order when its text differs; the record as it now stands, `None` when it is
/// gone, would not pass, or `change` refused it (false, core's throw: nothing written).
pub fn update(
    dir: &Path,
    id: &str,
    change: impl FnOnce(&mut Map<String, Value>) -> bool,
) -> Option<Map<String, Value>> {
    let file = dir.join(format!("{id}.json"));
    crate::state::change_json::<Map<String, Value>, ()>(&file, |current| {
        let Some(mut record) = current.and_then(parse_record) else {
            return crate::state::Change::Original;
        };
        if record.get("id").and_then(Value::as_str) != Some(id) {
            return crate::state::Change::Original;
        }
        if !change(&mut record) {
            return crate::state::Change::Fail(());
        }
        match parse_record(&Value::Object(record)) {
            Some(next) => crate::state::Change::Next(Value::Object(next.clone()), next),
            None => crate::state::Change::Original,
        }
    })?
    .ok()
}

/// `store.remove`: the record's file gone.
pub fn remove(dir: &Path, id: &str) {
    let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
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
        assert_eq!(label(&r), "abcd1234");
    }
}
