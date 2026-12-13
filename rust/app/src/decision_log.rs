//! The Decision log as decisions/log.ts `decisionLog(...).read` reads it: the profile's
//! `decision-log/<YYYY-MM>.jsonl` files from the filter's month on, each complete line that parses
//! as one of its three entries (EntrySchema), newest first. A line JSON.parse and serde_json could
//! read apart, a file that is not a file, or ties across files (whose order the directory decides)
//! go to the original. `append` adds one line, as `decisionLog(...).append` does.

use std::path::Path;

use serde_json::{Map, Value};

const SITES: [&str; 4] = ["supervision", "relevance", "evidence", "guardrail"];
const STATUSES: [&str; 6] = [
    "accepted",
    "abstained",
    "unavailable",
    "skipped",
    "blocked",
    "overridden",
];
const BY: [&str; 3] = ["rules", "jev", "clef"];

/// One entry as EntrySchema reads it: a decision, an `opened` line or a `marked` one.
pub struct Entry {
    pub fields: Map<String, Value>,
    file: usize,
}

impl Entry {
    pub fn text(&self, name: &str) -> Option<&str> {
        self.fields.get(name).and_then(Value::as_str)
    }

    pub fn at(&self) -> &str {
        self.text("at").unwrap_or_default()
    }

    pub fn status(&self) -> &str {
        self.text("status").unwrap_or_default()
    }

    /// `isDecision`.
    pub fn is_decision(&self) -> bool {
        !["opened", "marked"].contains(&self.status())
    }
}

pub struct Filter<'a> {
    pub since: Option<&'a str>,
    pub session: Option<&'a str>,
    pub project: Option<&'a str>,
}

/// `append(entry)`: `entry` stamped with a new id and the time, one line added to its month's
/// file (the folder made 0700, a new file 0600). Best effort: a log that cannot be written never
/// fails the decision.
pub fn append(dir: &Path, entry: Map<String, Value>) {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let ms = crate::state::now_ms();
    let at = crate::state::iso(ms);
    let Some(id) = crate::receipt_write::ulid(ms) else {
        return;
    };
    let mut line = Map::new();
    line.insert("id".into(), Value::String(id));
    line.insert("at".into(), Value::String(at.clone()));
    line.extend(entry);
    let text = format!("{}\n", crate::js_json::compact(&Value::Object(line)));
    let _ = std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .and_then(|()| {
            std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .mode(0o600)
                .open(dir.join(format!("{}.jsonl", &at[..7])))
        })
        .and_then(|mut file| file.write_all(text.as_bytes()));
}

/// `read(filter)`: the entries matching `filter`, newest first.
pub fn read(dir: &Path, filter: &Filter) -> Option<Vec<Entry>> {
    if !dir.exists() {
        return Some(Vec::new());
    }
    let mut months: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(dir).ok()? {
        let name = entry.ok()?.file_name().into_string().ok();
        if let Some(name) = name.filter(|n| month(n))
            && filter
                .since
                .is_none_or(|from| name[..7] >= from[..7.min(from.len())])
        {
            months.push(name);
        }
    }
    months.sort();
    let mut entries = Vec::new();
    for (file, name) in months.iter().enumerate() {
        let path = dir.join(name);
        if !std::fs::metadata(&path).ok()?.is_file() {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        let complete = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
        for line in bytes[..complete].split(|b| *b == b'\n') {
            let line = std::str::from_utf8(line).ok()?;
            if filter.session.is_some_and(|s| !line.contains(s)) {
                continue;
            }
            let Some(fields) = parse(line)? else {
                continue;
            };
            let entry = Entry { fields, file };
            let field = |name: &str| entry.fields.get(name).and_then(Value::as_str);
            if filter.since.is_none_or(|from| entry.at() >= from)
                && filter.session.is_none_or(|s| field("session") == Some(s))
                && filter.project.is_none_or(|p| field("project") == Some(p))
            {
                entries.push(entry);
            }
        }
    }
    // Later lines first, so entries of the same instant read newest first too.
    entries.reverse();
    entries.sort_by(|a, b| b.at().cmp(a.at()));
    if entries
        .windows(2)
        .any(|w| w[0].at() == w[1].at() && w[0].file != w[1].file)
    {
        return None;
    }
    Some(entries)
}

/// `MONTH`: `<YYYY-MM>.jsonl`.
fn month(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 13
        && name.ends_with(".jsonl")
        && b[4] == b'-'
        && b[..7]
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || c.is_ascii_digit())
}

/// `parse`: `Some(Some(entry))`, `Some(None)` for a line core skips, `None` where serde_json
/// and JSON.parse could disagree (a lone surrogate, nesting past serde's limit).
fn parse(line: &str) -> Option<Option<Map<String, Value>>> {
    let Some(Value::Object(fields)) = crate::js_json::parse(line)? else {
        return Some(None);
    };
    Some(valid(&fields).then_some(fields))
}

/// EntrySchema: DecisionSchema, OpenedSchema or MarkedSchema; unknown keys are left aside.
fn valid(f: &Map<String, Value>) -> bool {
    let text = |k: &str| f.get(k).is_some_and(Value::is_string);
    let nullable = |k: &str| f.get(k).is_some_and(|v| v.is_string() || v.is_null());
    let optional = |k: &str, ok: &dyn Fn(&Value) -> bool| f.get(k).is_none_or(ok);
    let one_of = |k: &str, set: &[&str]| {
        f.get(k)
            .and_then(Value::as_str)
            .is_some_and(|v| set.contains(&v))
    };
    let at = f
        .get("at")
        .and_then(Value::as_str)
        .is_some_and(crate::schema::iso_datetime);
    if !text("id") || !at || !nullable("project") {
        return false;
    }
    match f.get("status").and_then(Value::as_str) {
        Some("opened") => text("session") && text("note"),
        Some("marked") => {
            nullable("session")
                && text("moment")
                && f.get("mark")
                    .is_some_and(|m| m.is_null() || m == "not-right")
        }
        _ => {
            one_of("site", &SITES)
                && nullable("session")
                && text("question")
                && nullable("rules")
                && nullable("answer")
                && one_of("by", &BY)
                && one_of("status", &STATUSES)
                && f.get("changed").is_some_and(Value::is_boolean)
                && optional("margin", &Value::is_number)
                && optional("probabilities", &|p| {
                    p.as_object()
                        .is_some_and(|m| m.values().all(Value::is_number))
                })
                && optional("latencyMs", &Value::is_number)
                && optional("note", &Value::is_string)
                && optional("repeat", &|r| r == true)
                && optional("reason", &Value::is_string)
                && optional("override", &|o| {
                    o.as_str()
                        .is_some_and(|o| ["yes", "confirmed", "force"].contains(&o))
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_as_entry_schema_reads_them() {
        let ok = |l: &str| parse(l).unwrap().is_some();
        assert!(ok(
            r#"{"id":"a","at":"2026-12-01T10:00:00.000Z","session":null,"project":null,"status":"marked","moment":"m","mark":null}"#
        ));
        assert!(ok(
            r#"{"id":"a","at":"2026-12-01T10:00:00.000Z","session":"s","project":"p","status":"opened","note":"n"}"#
        ));
        assert!(ok(
            r#"{"id":"a","at":"2026-12-01T10:00:00.000Z","site":"guardrail","session":null,"project":null,"question":"q","rules":null,"answer":"block","by":"rules","status":"blocked","changed":true,"extra":1}"#
        ));
        assert!(!ok(
            r#"{"id":"a","at":"2026-12-01T10:00:00.000Z","site":"guardrail","project":null,"question":"q","rules":null,"answer":"block","by":"rules","status":"blocked","changed":true}"#
        ));
        assert!(!ok(
            r#"{"id":"a","at":"2026-12-01","session":null,"project":null,"status":"marked","moment":"m","mark":null}"#
        ));
        assert!(parse("{nope").unwrap().is_none());
        assert!(month("2026-12.jsonl") && !month("2026-1.jsonl"));
    }
}
