//! The vault's receipts as receipts/store.ts `listReceipts` reads them, for the daily note: every
//! file under receipts/ named as a receipt, newest first, its frontmatter checked against
//! ReceiptSchema. `None` for anything the original would read otherwise or refuse: a link on the
//! way, a file shared/formats/yaml.rs leaves to the original, or a receipt the schema refuses.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

const TYPES: [&str; 4] = ["session", "skill", "decision", "action"];
/// receipts/policy.ts RECORD_KINDS.
pub(crate) const KINDS: [&str; 13] = [
    "decision",
    "guardrail",
    "vault-change",
    "connection",
    "refresh",
    "automation",
    "capture",
    "merge",
    "phone",
    "answer",
    "worktree-cleanup",
    "bot-suggestions",
    "share",
];
const FIELDS: [&str; 18] = [
    "type",
    "kind",
    "id",
    "profile",
    "project",
    "session",
    "actor",
    "org",
    "person",
    "agent",
    "started",
    "ended",
    "status",
    "command",
    "decisions",
    "inputs",
    "outputs",
    "cost",
];
/// vault/notes.ts NOTE_FIELDS: what writeNote manages, left out of a receipt's own fields.
pub(crate) const NOTE_FIELDS: [&str; 3] = ["created", "updated", "source"];
const CROCKFORD: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// One receipt as the daily note reads it.
pub struct Receipt {
    /// Vault-relative: `receipts/YYYY/MM/<file>`.
    pub path: String,
    pub id: String,
    pub kind: Option<String>,
    pub status: String,
    pub started: String,
    pub outputs: Map<String, Value>,
    /// The body's first line.
    pub summary: String,
    /// Everything under the frontmatter.
    pub body: String,
    /// The frontmatter's own fields, as read.
    pub fields: Map<String, Value>,
}

/// `listReceipts(vault, Infinity)`: newest first.
pub fn list(vault: &Path) -> Option<Vec<Receipt>> {
    files(vault)?.iter().map(|path| read(vault, path)).collect()
}

/// `receiptFiles`: every receipt file's vault-relative path, newest first by its name's key.
pub fn files(vault: &Path) -> Option<Vec<String>> {
    let root = vault.join("receipts");
    let mut found = Vec::new();
    match fs::symlink_metadata(&root) {
        Err(_) if !root.exists() => return Some(Vec::new()),
        Ok(meta) if meta.is_dir() => walk(&root, "", &mut found)?,
        _ => return None,
    }
    found.sort_by(|a: &(String, String), b| b.0.cmp(&a.0));
    if found.windows(2).any(|w| w[0].0 == w[1].0) {
        return None;
    }
    Some(
        found
            .into_iter()
            .map(|(_, rel)| format!("receipts/{rel}"))
            .collect(),
    )
}

/// Every receipt-named file under `dir`, with its sort key; a link anywhere is the original's.
fn walk(dir: &Path, prefix: &str, found: &mut Vec<(String, String)>) -> Option<()> {
    for entry in fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        let rel = format!("{prefix}{name}");
        let kind = entry.file_type().ok()?;
        if kind.is_symlink() {
            return None;
        }
        if let Some(key) = key(&name) {
            if !kind.is_file() {
                return None;
            }
            found.push((key, rel.clone()));
        }
        if kind.is_dir() {
            walk(&entry.path(), &format!("{rel}/"), found)?;
        }
    }
    Some(())
}

/// `receiptName`: `<YYYYMMDDTHHMMSSZ>-<type>-<ULID>.md` gives the key `<stamp>-<ULID>`.
pub(crate) fn key(file: &str) -> Option<String> {
    let stem = file.strip_suffix(".md")?;
    let (stamp, rest) = stem.split_at_checked(16)?;
    let s = stamp.as_bytes();
    let stamp_ok = s.iter().enumerate().all(|(i, c)| match i {
        8 => *c == b'T',
        15 => *c == b'Z',
        _ => c.is_ascii_digit(),
    });
    let rest = rest.strip_prefix('-')?;
    let (kind, id) = rest.split_once('-')?;
    (stamp_ok && TYPES.contains(&kind) && ulid(id)).then(|| format!("{stamp}-{id}"))
}

/// lib/ids.ts ULID: `[0-7]` then 25 Crockford characters.
pub(crate) fn ulid(id: &str) -> bool {
    id.len() == 26
        && id.starts_with(|c: char| ('0'..='7').contains(&c))
        && id.chars().all(|c| CROCKFORD.contains(c))
}

/// `readReceipt`: the note, its own fields through ReceiptSchema, and its summary.
pub fn read(vault: &Path, path: &str) -> Option<Receipt> {
    let text = fs::read_to_string(vault.join(path)).ok()?;
    if text.contains('\r') || !text.starts_with("---\n") {
        return None;
    }
    let closing = text[3..].find("\n---\n")?;
    let body = &text[3 + closing + 5..];
    let Value::Object(mut fields) = crate::shared::formats::yaml::parse(&text[4..4 + closing])?
    else {
        return None;
    };
    for name in NOTE_FIELDS {
        fields.remove(name);
    }
    if fields.keys().any(|k| !FIELDS.contains(&k.as_str())) {
        return None;
    }
    let text_of = |name: &str| fields.get(name).and_then(Value::as_str);
    let optional_text = |name: &str| fields.get(name).is_none_or(Value::is_string);
    let kind = match fields.get("kind") {
        None => None,
        Some(Value::String(kind)) if KINDS.contains(&kind.as_str()) => Some(kind.clone()),
        Some(_) => return None,
    };
    let valid = TYPES.contains(&text_of("type")?)
        && ulid(text_of("id")?)
        && text_of("profile").is_some()
        && optional_text("project")
        && optional_text("session")
        && optional_text("actor")
        && optional_text("org")
        && optional_text("person")
        && fields.get("agent").is_none_or(|a| {
            a.as_str()
                .is_some_and(|a| crate::profile::config::AGENTS.contains(&a))
        })
        && note_time(text_of("started")?)
        && fields
            .get("ended")
            .is_none_or(|e| e.as_str().is_some_and(note_time))
        && ["ok", "failed", "blocked"].contains(&text_of("status")?)
        && text_of("command").is_some()
        && fields
            .get("decisions")
            .is_none_or(|d| d.as_array().is_some_and(|d| d.iter().all(decision)))
        && fields.get("inputs").is_none_or(Value::is_object)
        && fields.get("outputs").is_none_or(Value::is_object)
        && fields
            .get("cost")
            .is_none_or(|c| c.as_f64().is_some_and(|c| c >= 0.0));
    if !valid {
        return None;
    }
    let fields = fields.clone();
    Some(Receipt {
        path: path.to_string(),
        id: text_of("id")?.to_string(),
        kind,
        status: text_of("status")?.to_string(),
        started: text_of("started")?.to_string(),
        outputs: match fields.get("outputs") {
            Some(Value::Object(outputs)) => outputs.clone(),
            _ => Map::new(),
        },
        summary: body.split('\n').next().unwrap_or("").to_string(),
        body: body.to_string(),
        fields,
    })
}

/// receipts/schema.ts DecisionSchema: one Faro answer as a receipt keeps it, with its question and
/// the backend that answered.
fn decision(entry: &Value) -> bool {
    let Some(fields) = entry.as_object() else {
        return false;
    };
    let unit = |v: Option<&Value>| {
        v.and_then(Value::as_f64)
            .is_some_and(|p| (0.0..=1.0).contains(&p))
    };
    let per_name = |v: Option<&Value>| {
        v.and_then(Value::as_object)
            .is_some_and(|m| m.values().all(|p| unit(Some(p))))
    };
    let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    let has_only = |allowed: &[&str]| keys.iter().all(|k| allowed.contains(k));
    let common = fields.get("question").is_some_and(Value::is_string)
        && fields
            .get("backend")
            .and_then(Value::as_str)
            .is_some_and(|b| ["rules", "jev", "clef", "rules-fallback", "adapter"].contains(&b));
    let ranked = [
        "question",
        "kind",
        "answer",
        "probabilities",
        "confidence",
        "backend",
    ];
    common
        && match fields.get("kind").and_then(Value::as_str) {
            Some("Choice") => {
                has_only(&ranked)
                    && fields.get("answer").is_some_and(Value::is_string)
                    && per_name(fields.get("probabilities"))
                    && unit(fields.get("confidence"))
            }
            Some("Score") => {
                has_only(&ranked)
                    && unit(fields.get("answer"))
                    && per_name(fields.get("probabilities"))
                    && unit(fields.get("confidence"))
            }
            Some("Noul") => {
                has_only(&["question", "kind", "answer", "probabilities", "backend"])
                    && fields.get("answer").is_some_and(Value::is_boolean)
                    && unit(fields.get("probabilities"))
            }
            _ => false,
        }
}

/// lib/time.ts NoteTimeSchema: `YYYY-MM-DDTHH:mm[:ss]` (local), or an ISO time in UTC.
fn note_time(value: &str) -> bool {
    local_form(value) || crate::shared::formats::schema::iso_datetime(value)
}

pub fn local_form(value: &str) -> bool {
    let b = value.as_bytes();
    (b.len() == 16 || (b.len() == 19 && b[16] == b':'))
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            _ => c.is_ascii_digit(),
        })
}

/// `new Date(started)` as the daily note shows it: its local day and HH:mm. `Some(None)` for no
/// date; `None` for a time this does not place as V8 does (a day past the month's end, which V8
/// rolls over, or a local time a clock change skips).
pub fn when(started: &str) -> Option<Option<(String, String)>> {
    let Some(at) = started_ms(started)? else {
        return Some(None);
    };
    let local = crate::shared::local_time::at(at)?;
    Some(Some((
        local.day(),
        format!("{:02}:{:02}", local.hour, local.minute),
    )))
}

/// `Date.parse(started)` of a receipt's note time: `Some(None)` for NaN, `None` for a time this
/// does not place as V8 does.
pub fn started_ms(started: &str) -> Option<Option<i64>> {
    let n = |from: usize, to: usize| started.get(from..to)?.parse::<i64>().ok();
    let (year, month, day, hour, minute) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?);
    let second = if started.len() > 16 && started.as_bytes()[16] == b':' {
        n(17, 19)?
    } else {
        0
    };
    if !(1..=12).contains(&month) {
        return Some(None);
    }
    if day < 1
        || day > crate::shared::calendar::days_in(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let naive = ((crate::shared::calendar::days_from_civil(year, month, day) * 24 + hour) * 60
        + minute)
        * 60_000
        + second * 1000;
    let at = if local_form(started) {
        let shown = &started[..16];
        // A time the zone's clock shows: one of the offsets around it gives it back.
        [naive - 86_400_000, naive, naive + 86_400_000]
            .iter()
            .filter_map(|probe| {
                let offset = crate::shared::local_time::offset_ms(*probe)?;
                let t = naive - offset;
                (crate::shared::local_time::at(t)?.minute() == shown).then_some(t)
            })
            .next()?
    } else {
        // An ISO time: `.sss` beyond milliseconds is the original's.
        let fraction = started.get(20..started.len() - 1).unwrap_or("");
        if fraction.len() > 3 {
            return None;
        }
        let millis = if fraction.is_empty() {
            0
        } else {
            format!("{fraction:0<3}").parse::<i64>().ok()?
        };
        naive + millis
    };
    Some(Some(at))
}

/// A `ReceiptEntry` as the CLI prints it: the receipt as ReceiptSchema parses it (its fields in
/// the schema's order, the defaults filled in), its summary and body. `None` when an object in it
/// has a key JS would put first (an array index), so the original orders it.
pub fn entry(r: &Receipt) -> Option<Value> {
    let mut receipt = Map::new();
    for name in FIELDS {
        let value = match (r.fields.get(name), name) {
            (Some(Value::Array(decisions)), "decisions") => Value::Array(
                decisions
                    .iter()
                    .map(decision_entry)
                    .collect::<Option<_>>()?,
            ),
            (Some(value), _) => value.clone(),
            (None, "decisions") => Value::Array(Vec::new()),
            (None, "inputs" | "outputs") => Value::Object(Map::new()),
            (None, _) => continue,
        };
        receipt.insert(name.to_string(), value);
    }
    let receipt = Value::Object(receipt);
    if index_keys(&receipt) {
        return None;
    }
    Some(serde_json::json!({
        "path": r.path, "receipt": receipt, "summary": r.summary, "body": r.body,
    }))
}

/// A recorded Faro answer in DecisionSchema's order.
fn decision_entry(entry: &Value) -> Option<Value> {
    let fields = entry.as_object()?;
    let mut out = Map::new();
    for name in [
        "question",
        "kind",
        "answer",
        "probabilities",
        "confidence",
        "backend",
    ] {
        if let Some(value) = fields.get(name) {
            out.insert(name.to_string(), value.clone());
        }
    }
    Some(Value::Object(out))
}

/// Whether an object anywhere in `value` has an array-index key, which JS lists first.
fn index_keys(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(k, v)| {
            (k == "0"
                || (!k.starts_with('0') && !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())))
                || index_keys(v)
        }),
        Value::Array(items) => items.iter().any(index_keys),
        _ => false,
    }
}

/// receipts/policy.ts `meaningfulReceipt`.
pub fn meaningful(r: &Receipt) -> bool {
    let outputs = &r.outputs;
    let kind = r.kind.as_deref();
    if let Some(Value::String(target)) = outputs.get("target")
        && (target == "daily" || target.starts_with("daily/"))
    {
        return false;
    }
    let ok = r.status == "ok";
    match kind {
        Some("refresh") => {
            ok && (outputs
                .get("refreshed")
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty())
                || outputs
                    .get("notesWritten")
                    .and_then(Value::as_f64)
                    .is_some_and(|n| n > 0.0))
        }
        Some("automation" | "merge") => false,
        Some("capture") => ok,
        _ if ok => match kind {
            Some("decision" | "vault-change" | "connection" | "phone" | "answer" | "share") => true,
            Some("guardrail") => ["override", "via", "dangerousFlags", "sandboxOverride"]
                .iter()
                .any(|k| outputs.get(*k).is_some_and(Value::is_string)),
            _ => false,
        },
        _ => {
            kind == Some("guardrail")
                && outputs
                    .get("error")
                    .and_then(|e| e.get("code"))
                    .and_then(Value::as_str)
                    == Some("guardrail_blocked")
        }
    }
}

/// `receiptLink`: the wikilink a log line points at a receipt with.
pub fn link(path: &str) -> String {
    format!("[[{}|receipt]]", path.strip_suffix(".md").unwrap_or(path))
}

/// `receiptLogLine`: the summary, its `[[` and `]]` taken out, then the link.
pub fn log_line(summary: &str, path: &str) -> String {
    let mut out = String::new();
    let mut rest = summary;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("[[") || rest.starts_with("]]") {
            rest = &rest[2..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    format!("{out} {}", link(path))
}
