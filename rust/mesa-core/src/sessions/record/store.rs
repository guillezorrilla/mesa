//! Session records as sessions/record/store.ts reads them (`scan`, `readable`, `get`, `find`):
//! `<id>.json` in the profile's sessions folder, parsed by SessionRecordSchema (record.ts) through
//! shared/formats/schema.rs, its unknown top-level keys stripped. A file reads, does not (the store leaves it out
//! and Doctor names it), or this port is not sure of it (a file serde_json and JSON.parse could
//! read apart, bytes that are not UTF-8), which is `None`, for the original.

use std::path::Path;

use crate::cli::output::Failure;
use serde_json::{Map, Value};

use crate::profile::context::is_session_id;
use crate::receipts::store::ulid;
use crate::shared::formats::schema::*;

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
        ("apiAsk", only(true.into())),
        ("agentSessionId", o(text())),
        ("forkOf", o(text())),
        ("forkPoint", o(text())),
        ("forkCut", o(text())),
        ("view", o(Enum(&["terminal", "structured"]))),
        ("goal", o(text())),
        ("brief", only(true.into())),
        ("keepAwake", only(true.into())),
        (
            "coordinatorAnswer",
            o(obj(vec![
                ("answer", Enum(&["allow", "deny"])),
                ("by", text()),
                ("reason", text()),
                ("tool", opt(text())),
                ("at", Time),
            ])),
        ),
        ("task", o(text())),
        ("pinContext", o(text())),
        ("pinRefresh", only(true.into())),
        // The advisor it was started with, by id; none when it was started with none.
        (
            "advisor",
            o(obj(vec![
                ("from", Enum(&["session", "project", "advises"])),
                ("id", opt(text())),
                (
                    "checks",
                    opt(list(Enum(crate::bots::advisor::link::CHECKS))),
                ),
            ])),
        ),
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
                ("troubled", opt(Bool)),
            ])),
        ),
        // How a monitor check went (bots/checks).
        (
            "checked",
            o(obj(vec![
                ("at", Time),
                ("text", text()),
                ("found", opt(Bool)),
                ("blocked", opt(text())),
                ("failed", opt(Bool)),
            ])),
        ),
        ("bot", o(text())),
        // The Slack thread its bot answers in it; none on the bot's Home.
        (
            "slack",
            o(obj(vec![("channel", text()), ("thread", text())])),
        ),
        // A separate chat with its bot, beside the Home.
        ("botChat", only(true.into())),
        // The group of bots it has its bot's turns of (ADR-0068).
        ("botGroup", o(text())),
        // The request of another bot it works on (bots/passes).
        ("botPass", o(text())),
        (
            "permissionMode",
            o(Enum(crate::agents::permission_modes::RECORD_MODE_NAMES)),
        ),
        (
            "agentMode",
            o(Enum(crate::agents::permission_modes::KEPT_MODES)),
        ),
        ("skills", o(list(text()))),
        // The apps its bot may not use (bots/apps.rs).
        ("appsOff", o(crate::bots::store::apps_off())),
        ("reads", o(list(text()))),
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
                ("throughCount", o(int(0.0, SAFE))),
                ("upTo", o(Time)),
                ("upToCount", o(int(0.0, SAFE))),
                ("spanSize", o(int(1.0, SAFE))),
                ("spanHash", o(text())),
            ])),
        ),
        (
            "captureSources",
            o(crate::shared::formats::schema::record(obj(vec![
                ("version", text()),
                ("digest", text()),
                ("size", int(1.0, SAFE)),
                ("after", o(Time)),
                ("skip", o(int(0.0, SAFE))),
            ]))),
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
        // Who the Managed config said it was for when it was made.
        ("org", o(text())),
        ("person", o(text())),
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
        // The pull request its bot was given in it (mesa bots send); a ticket is under `from`.
        (
            "pull",
            o(obj(vec![("project", text()), ("number", int(1.0, SAFE))])),
        ),
        (
            "review",
            o(obj(vec![
                ("pr", int(1.0, SAFE)),
                ("round", int(1.0, SAFE)),
                ("mode", Enum(&crate::prs::review::defaults::MODES)),
                ("head", Matches(|s| hex(s, 40..=64))),
            ])),
        ),
        ("handoffFrom", o(Matches(is_session_id))),
        ("stoppedBy", o(Matches(is_session_id))),
        ("resumedFrom", o(text())),
        ("resumedBy", o(text())),
        // `closed` when the person closed it (mesa bots chats close), until its next wake.
        (
            "sleeping",
            o(obj(vec![("at", text()), ("closed", only(true.into()))])),
        ),
        (
            "limited",
            o(obj(vec![("at", text()), ("resets", o(text()))])),
        ),
        ("switching", o(obj(vec![("at", text())]))),
        // The share it was started from, by id (mesa open --from-share); never its key.
        ("fromShare", o(text())),
        // The session whose folder holds that share's files: this one, or the one it goes on from.
        ("shareFiles", o(Matches(is_session_id))),
        (
            "shared",
            o(obj(vec![
                ("id", text()),
                ("at", text()),
                ("expiresAt", text()),
            ])),
        ),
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
            ("task", opt(text())),
            ("labelled", opt(Bool)),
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
                    opt(Enum(&[
                        "response",
                        "change",
                        "browser",
                        "notes",
                        "pull-request",
                    ])),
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
    let known = fielded(value)?;
    rules(&known).then(|| shaped(&known))
}

/// recordRules' message, which zod gives at the record's root.
const RULES: &str = "plain terminals need terminal kind and agent; General sessions need an absolute cwd and no worktree; additional projects need a project worktree and are each another project, once";

/// `store.get` of session `id`'s file when every field passes but recordRules: core's
/// invalid_config naming the file; none for any other file.
pub fn rules_refusal(dir: &Path, id: &str) -> Option<crate::cli::output::Failure> {
    let file = dir.join(format!("{id}.json"));
    let text = String::from_utf8(std::fs::read(&file).ok()?).ok()?;
    let known = fielded(&crate::shared::formats::js_json::parse(&text)??)?;
    (known.get("id")? == id && !rules(&known)).then(|| {
        let message = format!("{}: (root): {RULES}", file.display());
        crate::cli::output::Failure::new("invalid_config", message)
            .with(serde_json::json!({"issues": [{"path": "", "message": RULES}]}))
    })
}

/// A record's fields and events as the schema reads them, before recordRules.
fn fielded(value: &Value) -> Option<Map<String, Value>> {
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
    Some(known)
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
    let bytes = crate::shared::state::steady(|| std::fs::read(file)).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let Some(value) = crate::shared::formats::js_json::parse(&text)? else {
        return Some(None);
    };
    Some(parse_record(&value).filter(|record| record["id"] == id))
}

/// The ids of the record files in `dir` (`RECORD_FILE`, a file, links not followed), sorted as
/// readdirSync lists them (libuv's scandir); none when it is absent, `None` when it does not list.
pub fn ids(dir: &Path) -> Option<Vec<String>> {
    let entries = match crate::shared::state::steady(|| std::fs::read_dir(dir)) {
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
/// and how many files do not. A file removed since it was listed is gone.
pub fn scan(dir: &Path) -> Option<(Vec<Map<String, Value>>, usize)> {
    let mut records = Vec::new();
    let mut unreadable = 0;
    for id in ids(dir)? {
        let file = dir.join(format!("{id}.json"));
        match read(&file, &id) {
            Some(Some(record)) => records.push(record),
            Some(None) => unreadable += 1,
            None if !file.exists() => {}
            None => return None,
        }
    }
    let at = |r: &Map<String, Value>| r["startedAt"].as_str().unwrap_or_default().to_owned();
    records.sort_by(|a, b| crate::shared::text::collate::locale_cmp(&at(a), &at(b)));
    Some((records, unreadable))
}

/// `store.unreadable()`: why each record file that does not read fails, in listing order and
/// core's words (readJson, parseWith, `own`); `None` for a schema issue inside an object, whose
/// zod wording is the original's.
pub fn reasons(dir: &Path) -> Option<Vec<String>> {
    let mut reasons = Vec::new();
    for id in ids(dir)? {
        let file = dir.join(format!("{id}.json"));
        if read(&file, &id)?.is_none() {
            reasons.push(reason(&file)?);
        }
    }
    Some(reasons)
}

/// `store.list()`: every record, oldest first by `startedAt`; the first file that does not read
/// refuses them all, in `record`'s words. A file gone between the listing and its read is gone.
pub fn listed(dir: &Path) -> Result<Vec<Map<String, Value>>, Failure> {
    let shown = dir.display().to_string();
    let listed = match std::fs::read_dir(dir) {
        Ok(listed) => listed,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(Failure::internal(crate::shared::state::node_error(
                &e, "scandir", &shown,
            )));
        }
    };
    let mut ids = Vec::new();
    for entry in listed {
        let entry = entry.map_err(|e| {
            Failure::internal(crate::shared::state::node_error(&e, "scandir", &shown))
        })?;
        // A name that is not UTF-8 reaches node mangled, which RECORD_FILE does not match.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if let Some(id) = name.strip_suffix(".json").filter(|id| is_session_id(id))
            && entry.file_type().is_ok_and(|t| t.is_file())
        {
            ids.push(id.to_owned());
        }
    }
    ids.sort();
    let mut records = Vec::new();
    for id in ids {
        match record(dir, &id) {
            Ok(found) => records.push(found),
            Err(failure) if failure.code == "not_found" => {}
            Err(failure) => return Err(failure),
        }
    }
    let at = |r: &Map<String, Value>| r["startedAt"].as_str().unwrap_or_default().to_owned();
    records.sort_by(|a, b| crate::shared::text::collate::locale_cmp(&at(a), &at(b)));
    Ok(records)
}

/// Why record file `file`, which does not read, fails, in core's words; `None` as for `reasons`.
fn reason(file: &Path) -> Option<String> {
    let shown = file.to_str()?;
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let received = match crate::shared::formats::js_json::parse(&text)? {
        None => return Some(format!("{shown}: not valid JSON")),
        Some(Value::Object(o)) => {
            let record = parse_record(&Value::Object(o))?;
            return Some(format!("{shown}: id is {}", record["id"].as_str()?));
        }
        Some(Value::Array(_)) => "array",
        Some(Value::Null) => "null",
        Some(Value::String(_)) => "string",
        Some(Value::Number(_)) => "number",
        Some(Value::Bool(_)) => "boolean",
    };
    Some(format!(
        "{shown}: (root): Invalid input: expected object, received {received}"
    ))
}

/// `store.get(id)`'s refusal of session `id`'s record file that does not read: core's
/// invalid_config where this port words it (recordRules, `reason`), else a plain one naming the
/// file.
pub fn unreadable(dir: &Path, id: &str) -> crate::cli::output::Failure {
    let file = dir.join(format!("{id}.json"));
    rules_refusal(dir, id).unwrap_or_else(|| {
        let message = reason(&file)
            .unwrap_or_else(|| format!("{}: not a session record Mesa reads", file.display()));
        crate::cli::output::Failure::new("invalid_config", message)
    })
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

/// `store.get(id)`: the record, or core's error in its words (fileOf, readJson, parseWith, `own`).
pub fn record(dir: &Path, id: &str) -> Result<Map<String, Value>, Failure> {
    if crate::profile::context::is_foreign_id(id) {
        return Err(Failure::new(
            "not_found",
            format!("{id}: session not managed by mesa"),
        ));
    }
    let file = dir.join(format!("{id}.json"));
    if !is_session_id(id) || !file.exists() {
        return Err(Failure::new("not_found", format!("no session {id}")));
    }
    let shown = file.display().to_string();
    let text = crate::shared::state::read_text(&file)?;
    let invalid = |why: String| Failure::new("invalid_config", format!("{shown}: {why}"));
    let value = match crate::shared::formats::js_json::parse(&text) {
        Some(Some(value)) => value,
        _ => return Err(invalid("not valid JSON".into())),
    };
    let received = match &value {
        Value::Object(_) => None,
        Value::Array(_) => Some("array"),
        Value::Null => Some("null"),
        Value::String(_) => Some("string"),
        Value::Number(_) => Some("number"),
        Value::Bool(_) => Some("boolean"),
    };
    if let Some(received) = received {
        return Err(invalid(format!(
            "(root): Invalid input: expected object, received {received}"
        )));
    }
    // A field the schema refuses: zod names the field; the record is one Mesa did not write.
    let record = parse_record(&value).ok_or_else(|| invalid("not a session record".into()))?;
    match record["id"].as_str() {
        Some(own) if own == id => Ok(record),
        own => Err(invalid(format!("id is {}", own.unwrap_or_default()))),
    }
}

/// `store.find(id)`: the record, `Ok(None)` for none (not an id, no file), `Err` when its file
/// does not read (find throws then); `None` when unsure.
pub fn find(dir: &Path, id: &str) -> Option<Result<Option<Map<String, Value>>, ()>> {
    if crate::profile::context::is_foreign_id(id) || !is_session_id(id) {
        return Some(Ok(None));
    }
    let file = dir.join(format!("{id}.json"));
    if !file.exists() {
        return Some(Ok(None));
    }
    Some(read(&file, id)?.map(Some).ok_or(()))
}

/// A record patch: each field set to a value, or `None` to drop it (an `undefined` in core's).
pub type Patch = Vec<(&'static str, Option<Value>)>;

/// `store.update(id, patch)`: under the record's lock (shared/state.rs), `change` gets the record as it
/// is now and gives the fields to set; the record is written back as StoredRecordSchema keeps it
/// (known fields in the schema's order, a newer Mesa's fields after them) and given as written.
/// `Err` is core's error message for a record gone (`not_found`); `None` when the record or its
/// patched form does not read here, for the original.
pub fn update(
    dir: &Path,
    id: &str,
    change: impl FnOnce(&Map<String, Value>) -> Patch,
) -> Option<Result<Map<String, Value>, String>> {
    changed(dir, id, false, |record| {
        for (k, v) in change(record) {
            match v {
                Some(v) => record.insert(k.to_owned(), v),
                None => record.remove(k),
            };
        }
        Ok(())
    })
}

/// `store.update` with `change` editing the record in place: false is core's throw (nothing
/// written). The record as written; `None` when it is gone, refused, or the original's.
pub fn edit(
    dir: &Path,
    id: &str,
    change: impl FnOnce(&mut Map<String, Value>) -> bool,
) -> Option<Map<String, Value>> {
    edit_with_lock(dir, id, false, change)
}

pub(super) fn edit_with_lock(
    dir: &Path,
    id: &str,
    now: bool,
    change: impl FnOnce(&mut Map<String, Value>) -> bool,
) -> Option<Map<String, Value>> {
    changed(dir, id, now, |record| {
        change(record).then_some(()).ok_or_else(String::new)
    })?
    .ok()
}

/// What `update` and `edit` share: `change` on the record under its lock, `Err` its refusal.
fn changed(
    dir: &Path,
    id: &str,
    now: bool,
    change: impl FnOnce(&mut Map<String, Value>) -> Result<(), String>,
) -> Option<Result<Map<String, Value>, String>> {
    let file = dir.join(format!("{id}.json"));
    let mut read = None;
    let apply = |current: Option<&Value>| {
        use crate::shared::state::Change;
        let Some(current) = current else {
            return Change::Fail(format!("no session {id}"));
        };
        let Some(mut next) = parse_record(current).filter(|r| r["id"] == id) else {
            return Change::Original;
        };
        if let Err(e) = change(&mut next) {
            return Change::Fail(e);
        }
        let names: Vec<&str> = fields().iter().map(|(n, _)| *n).collect();
        let extra = |k: &str| !names.contains(&k) && k != "events" && k != "finalReply";
        let Some(mut written) = parse_record(&Value::Object(next)) else {
            return Change::Original;
        };
        for (k, v) in current.as_object().into_iter().flatten() {
            if extra(k) {
                written.insert(k.clone(), v.clone());
            }
        }
        if (current.get("pinContext") != written.get("pinContext")
            || current.get("agentSessionId") != written.get("agentSessionId"))
            && super::privacy::remember(dir, &written).is_none()
        {
            return Change::Fail("cannot protect private conversation".to_owned());
        }
        read = Some(written.clone());
        Change::Next(Value::Object(written), ())
    };
    let changed = if now {
        crate::shared::state::change_json_now(&file, apply)
    } else {
        crate::shared::state::change_json(&file, apply)
    }?;
    Some(changed.map(|()| read.unwrap_or_default()))
}

/// `store.remove(id)`: the record's file deleted under its lock; `None` when the lock is held.
pub fn remove(dir: &Path, id: &str) -> Option<()> {
    let file = dir.join(format!("{id}.json"));
    crate::shared::state::locked(&file, || {
        // Profile moves can bring a private record here before its first local update.
        if let Some(record) = get(dir, id) {
            super::privacy::remember(dir, &record)?;
        }
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(crate::hooks::rewake::signal(dir, id));
        Some(())
    })?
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

/// labels.ts `sessionTitle`: a managed session's name, a review's label, its agent's name, its goal's first line
/// (format.ts `firstLine`), else `fallback`.
pub fn title(r: &Value, fallback: &str) -> String {
    let text = |k: &str| r.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
    if r.get("managed") == Some(&Value::Bool(false)) {
        return fallback.to_owned();
    }
    if let Some(name) = text("name") {
        return name.to_owned();
    }
    if let Some(review) = r.get("review").filter(|v| v.is_object()) {
        let n = |k: &str| {
            let n = review[k].as_f64().unwrap_or(f64::NAN);
            cli_help::js::number_to_string(n)
        };
        let mode = review["mode"].as_str().unwrap_or("undefined");
        return format!(
            "Review #{} \u{b7} round {} \u{b7} {mode}",
            n("pr"),
            n("round")
        );
    }
    if let Some(agent) = text("agentName") {
        return agent.to_owned();
    }
    let goal = text("goal").map(|g| {
        let line = crate::shared::formats::schema::js_trim(g)
            .split('\n')
            .next()
            .unwrap_or_default();
        line.strip_suffix('\r').unwrap_or(line).to_owned()
    });
    goal.filter(|g| !g.is_empty())
        .unwrap_or_else(|| fallback.to_owned())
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
    let ulid = crate::receipts::write::ulid(crate::shared::state::now_ms())?;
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
    crate::audit::who::now().stamp(&mut record);
    let shaped = parse_record(&Value::Object(record))?;
    write(dir, &shaped)?;
    Some(shaped)
}

/// The store's `write`: `JSON.stringify(record, null, 2)` and a newline, atomically.
pub fn write(dir: &Path, record: &Map<String, Value>) -> Option<()> {
    super::privacy::remember(dir, record)?;
    let id = record.get("id")?.as_str()?;
    let text = format!(
        "{}\n",
        crate::shared::formats::js_json::pretty(&Value::Object(record.clone()))
    );
    crate::shared::state::write_atomic(&dir.join(format!("{id}.json")), text.as_bytes(), 0o666)
}

/// caller.ts `callerOf`: this profile's session whose window this runs in (`None` when its
/// record does not read here), and whether it runs in any Mesa window.
pub fn caller(profile: &str, dir: &Path) -> Option<(Option<Map<String, Value>>, bool)> {
    let Some(id) = crate::profile::context::window_id() else {
        return Some((None, false));
    };
    let window_profile = std::env::var("MESA_PROFILE").unwrap_or_else(|_| profile.to_owned());
    if window_profile != profile {
        return Some((None, true));
    }
    Some((find(dir, &id)?.ok()?, true))
}

/// record.ts `sessionEnded`: no live window, only a resume.
pub fn ended() -> crate::cli::output::Failure {
    crate::cli::output::Failure::new("not_found", "session ended; use mesa resume")
        .with(serde_json::json!({"safeNoSend": true}))
}

/// `sessionEnded` as the CLI prints it.
pub fn session_ended(json: bool) -> std::process::ExitCode {
    ended().answer(json)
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
