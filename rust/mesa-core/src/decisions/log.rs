//! The Decision log as decisions/log.ts `decisionLog(...).read` reads it: the profile's
//! `decision-log/<YYYY-MM>.jsonl` files from the filter's month on, each complete line that parses
//! as one of its three entries (EntrySchema), newest first, every value held as JS holds it. A
//! file that does not read is Node's error; ties across files (whose order the directory decides
//! in core) keep the months' order. `append` adds one line, as `decisionLog(...).append` does.

use std::collections::HashMap;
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

/// One entry as EntrySchema reads it: a decision, an `opened` line or a `marked` one. `fields`
/// hold JS values as js_json::parse_js does, a string with a lone surrogate as its marker.
pub struct Entry {
    pub fields: Map<String, Value>,
    texts: HashMap<String, String>,
}

impl Entry {
    /// A string field as js_json::text_of holds it: compare it with js_json::hold, write it with
    /// js_json::held_text (JSON) or held_lossy (a terminal).
    pub fn text(&self, name: &str) -> Option<&str> {
        self.texts.get(name).map(String::as_str)
    }

    pub fn at(&self) -> &str {
        self.text("at").unwrap_or_default()
    }

    pub fn status(&self) -> &str {
        self.text("status").unwrap_or_default()
    }

    /// The entry as EntrySchema outputs it: its schema's fields in order, the rest left out.
    pub fn data(&self) -> Value {
        let shape: &[&str] = match self.status() {
            "opened" => &["id", "at", "session", "project", "status", "note"],
            "marked" => &MARKED,
            _ => &[
                "id",
                "at",
                "site",
                "session",
                "project",
                "question",
                "rules",
                "answer",
                "by",
                "status",
                "changed",
                "margin",
                "probabilities",
                "latencyMs",
                "note",
                "repeat",
                "reason",
                "override",
            ],
        };
        let mut out = Map::new();
        for key in shape {
            if let Some(v) = self.fields.get(*key) {
                let v = match v {
                    Value::Object(m) => {
                        Value::Object(crate::shared::formats::js_json::object_order(m.clone()))
                    }
                    other => crate::shared::formats::js_json::normalize(other),
                };
                out.insert((*key).into(), v);
            }
        }
        Value::Object(out)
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
    let _ = write_entry(dir, entry, false, None, || Some(()));
}

pub(crate) fn try_append(
    dir: &Path,
    entry: Map<String, Value>,
    expected_len: Option<u64>,
    before_write: impl FnOnce() -> Option<()>,
) -> Option<()> {
    write_entry(dir, entry, true, expected_len, before_write)
}

// Keep new feedback and lesson deliveries together so prompt hooks never scan model history.
const IMPACT: &str = "impact.jsonl";

pub(crate) fn impact_version(dir: &Path) -> Option<u64> {
    match dir.join(IMPACT).metadata() {
        Ok(file) => Some(file.len()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(0),
        Err(_) => None,
    }
}

pub(crate) fn can_append_impact(dir: &Path) -> bool {
    let path = dir.join(IMPACT);
    matches!(path.try_exists(), Ok(false))
        || std::fs::OpenOptions::new()
            .read(true)
            .append(true)
            .open(path)
            .is_ok()
}

fn write_entry(
    dir: &Path,
    entry: Map<String, Value>,
    impact: bool,
    expected_len: Option<u64>,
    before_write: impl FnOnce() -> Option<()>,
) -> Option<()> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let ms = crate::shared::state::now_ms();
    let at = crate::shared::state::iso(ms);
    let id = crate::receipts::write::ulid(ms)?;
    let mut line = Map::new();
    line.insert("id".into(), Value::String(id));
    line.insert("at".into(), Value::String(at.clone()));
    line.extend(entry);
    let mut text = format!(
        "{}\n",
        crate::shared::formats::js_json::compact(&Value::Object(line))
    );
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .and_then(|()| {
            std::fs::OpenOptions::new()
                .read(impact)
                .append(true)
                .create(true)
                .mode(0o600)
                .open(if impact {
                    dir.join(IMPACT)
                } else {
                    dir.join(format!("{}.jsonl", &at[..7]))
                })
        })
        .and_then(|mut file| {
            use std::os::unix::fs::FileExt;
            // Serialize feedback and delivery. Any intervening append invalidates the hook snapshot.
            if impact {
                file.try_lock().map_err(std::io::Error::from)?;
                if let Some(len) = expected_len
                    && file.metadata()?.len() != len
                {
                    return Err(std::io::ErrorKind::WouldBlock.into());
                }
            }
            // Isolate a torn final entry from the next mark, especially an undo.
            if impact && let Some(last) = file.metadata()?.len().checked_sub(1) {
                let mut byte = [0];
                file.read_exact_at(&mut byte, last)?;
                if byte[0] != b'\n' {
                    text.insert_str(0, "!\n");
                }
            }
            before_write().ok_or(std::io::ErrorKind::WouldBlock)?;
            file.write_all(text.as_bytes())
        })
        .ok()
}

/// `read(filter)`: the entries matching `filter`, newest first; `None` when the log does not read.
pub fn read(dir: &Path, filter: &Filter) -> Option<Vec<Entry>> {
    read_all(dir, filter).ok()
}

/// `read(filter)`, or what reading the log throws, in Node's words. A line that is not UTF-8
/// reads as readFileSync decodes it.
pub fn read_all(dir: &Path, filter: &Filter) -> Result<Vec<Entry>, crate::cli::output::Failure> {
    read_matching(dir, filter, History::All)
}

pub(crate) fn marks(dir: &Path, project: Option<&str>) -> Option<Vec<Entry>> {
    read_matching(
        dir,
        &Filter {
            since: None,
            session: None,
            project,
        },
        History::Marks,
    )
    .ok()
}

pub(crate) fn prompt_history(
    dir: &Path,
    project: &str,
    deadline: std::time::Instant,
) -> Option<(Vec<Entry>, u64)> {
    let len = impact_version(dir).filter(|len| *len > 0)?;
    let entries = read_matching(
        dir,
        &Filter {
            since: None,
            session: None,
            project: Some(project),
        },
        History::Prompt(deadline),
    )
    .ok()?;
    Some((entries, len))
}

enum History {
    All,
    Monthly,
    Marks,
    Prompt(std::time::Instant),
}

pub(crate) fn monthly(dir: &Path, filter: &Filter) -> Option<Vec<Entry>> {
    read_matching(dir, filter, History::Monthly).ok()
}

fn read_matching(
    dir: &Path,
    filter: &Filter,
    history: History,
) -> Result<Vec<Entry>, crate::cli::output::Failure> {
    let marks_only = matches!(history, History::Marks);
    let deadline = if let History::Prompt(end) = history {
        Some(end)
    } else {
        None
    };
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let thrown = |e: std::io::Error, syscall: &str, path: &Path| {
        let shown = path.display().to_string();
        crate::cli::output::Failure::internal(crate::shared::state::node_error(&e, syscall, &shown))
    };
    let mut months: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(dir)
        .map_err(|e| thrown(e, "scandir", dir))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == IMPACT && !matches!(history, History::Monthly)
            || !marks_only
                && deadline.is_none()
                && month(&name)
                && filter
                    .since
                    .is_none_or(|from| name[..7] >= from[..7.min(from.len())])
        {
            months.push(name);
        }
    }
    months.sort();
    let mut entries = Vec::new();
    for name in &months {
        let path = dir.join(name);
        let bytes = if deadline.is_some() {
            // A bounded suffix cannot resurrect an undone lesson: its undo is always newer.
            crate::agents::reading::tail::Tail::default()
                .update(&path, "", 4 << 20)
                .map_err(|e| thrown(e, "read", &path))?
                .bytes
        } else {
            std::fs::read(&path).map_err(|e| thrown(e, "read", &path))?
        };
        let complete = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
        for line in bytes[..complete].split(|b| *b == b'\n') {
            if deadline.is_some_and(|end| std::time::Instant::now() >= end) {
                return Ok(Vec::new());
            }
            let line = String::from_utf8_lossy(line);

            if (marks_only && !line.contains("marked"))
                || filter.session.is_some_and(|s| !line.contains(s))
            {
                continue;
            }
            let Some(fields) = parse(&line) else {
                continue;
            };
            let texts = fields
                .iter()
                .filter_map(|(k, v)| {
                    Some((k.clone(), crate::shared::formats::js_json::text_of(v)?))
                })
                .collect();
            let entry = Entry { fields, texts };
            let field = |name: &str| entry.text(name);
            if filter.since.is_none_or(|from| entry.at() >= from)
                && filter.session.is_none_or(|s| {
                    field("session") == Some(&crate::shared::formats::js_json::hold(s))
                })
                && filter.project.is_none_or(|p| {
                    field("project") == Some(&crate::shared::formats::js_json::hold(p))
                })
            {
                entries.push(entry);
            }
        }
    }
    // Later lines first, so entries of the same instant read newest first too.
    entries.reverse();
    // Authorization follows append order, even across a wall clock correction.
    if !marks_only && deadline.is_none() {
        entries.sort_by(|a, b| b.at().cmp(a.at()));
    }
    Ok(entries)
}

/// `new Date(ms).toISOString()` for any year a Date holds: past 9999 or before 0, six digits
/// and a sign. `None` past a Date's range (RangeError: Invalid time value).
fn iso_any(ms: f64) -> Option<String> {
    if ms.is_nan() || ms.abs() > 8.64e15 {
        return None;
    }
    let ms = ms as i64;
    let (year, month, day, rest) = crate::shared::state::civil(ms);
    let year = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else {
        format!("{}{:06}", if year < 0 { '-' } else { '+' }, year.abs())
    };
    Some(format!(
        "{year}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    ))
}

/// `mesa decisions log` (cli decisions/log.ts over service.ts `log`): the Decision log of the
/// last `--days` days (default 7), newest first, for one session when given.
pub fn answer(call: &crate::cli::dispatch::Call) -> Option<std::process::ExitCode> {
    let json = call.json;
    let days = match call.values.value("days") {
        None => 7.0,
        // whole_number: trimmed digits, which parse.
        Some(d) if crate::cli::checks::whole_number(d) => {
            crate::shared::formats::schema::js_trim(d)
                .parse::<f64>()
                .unwrap_or_default()
        }
        Some(d) => {
            let message = format!("--days must be a whole number, not {d}");
            return Some(crate::cli::output::usage_error(json, &message));
        }
    };
    let since_ms = crate::shared::state::now_ms() as f64 - days * 86_400_000.0;
    let Some(from) = iso_any(since_ms) else {
        return Some(crate::cli::output::fail(
            json,
            "internal",
            "Invalid time value",
        ));
    };
    let session = call.values.value("session").filter(|s| !s.is_empty());
    let dir = crate::profile::context::path_of(call, "decisionLog");
    let filter = Filter {
        since: Some(&from),
        session,
        project: None,
    };
    let entries = match read_all(Path::new(&dir), &filter) {
        Ok(entries) => entries,
        Err(failure) => return Some(failure.answer(json)),
    };
    let rows: Vec<Vec<String>> = entries
        .iter()
        .map(|e| {
            // A time that does not read as one is shown as written.
            let at = crate::shared::formats::schema::iso_ms(e.at())
                .and_then(crate::receipts::write::note_time)
                .map_or_else(|| e.at().to_owned(), |t| t.replace('T', " "));
            let t = |k: &str| e.text(k).unwrap_or_default().to_owned();
            match e.status() {
                "opened" => vec![at, "opened".into(), t("session"), String::new(), t("note")],
                "marked" => vec![
                    at,
                    "marked".into(),
                    t("session"),
                    String::new(),
                    e.text("mark").unwrap_or("cleared").to_owned(),
                    t("moment"),
                ],
                _ => {
                    let answer = t("answer");
                    let shown = match e.text("rules") {
                        Some(rules) if !rules.is_empty() && e.text("answer") != Some(rules) => {
                            format!("{answer} (rules: {rules})")
                        }
                        _ => answer,
                    };
                    let why = e.text("note").or(e.text("reason")).unwrap_or_default();
                    vec![
                        at,
                        t("site"),
                        t("session"),
                        t("by"),
                        shown,
                        t("status"),
                        why.to_owned(),
                    ]
                }
            }
        })
        .collect();
    let text = if rows.is_empty() {
        "no decisions logged in this period".to_owned()
    } else {
        let refs: Vec<Vec<&str>> = rows
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        crate::cli::columns::columns(&refs).join("\n")
    };
    let data = Value::Array(entries.iter().map(Entry::data).collect());
    Some(crate::cli::output::say_data(json, &data, &text))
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

/// The keys DecisionSchema, OpenedSchema and MarkedSchema keep; zod's objects leave the rest aside.
const DECISION: [&str; 18] = [
    "id",
    "at",
    "site",
    "session",
    "project",
    "question",
    "rules",
    "answer",
    "by",
    "status",
    "changed",
    "margin",
    "probabilities",
    "latencyMs",
    "note",
    "repeat",
    "reason",
    "override",
];
const OPENED: [&str; 6] = ["id", "at", "session", "project", "status", "note"];
pub(crate) const MARKS: [&str; 5] = ["not-right", "helpful", "wrong", "irrelevant", "outdated"];
const MARKED: [&str; 13] = [
    "id", "at", "session", "project", "status", "moment", "mark", "lesson", "digest", "when",
    "path", "tool", "failure",
];

/// `parse`: the entry with the keys EntrySchema keeps, every value held as js_json::parse_js
/// holds it; none for a line core skips.
fn parse(line: &str) -> Option<Map<String, Value>> {
    let value = crate::shared::formats::js_json::parse_js(line)?;
    let all = crate::shared::formats::js_json::entries(&value)?;
    if !valid(all) {
        return None;
    }
    let keys: &[&str] = match all.get("status").and_then(Value::as_str) {
        Some("opened") => &OPENED,
        Some("marked") => &MARKED,
        _ => &DECISION,
    };
    Some(
        all.iter()
            .filter(|(k, _)| keys.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
}

/// EntrySchema: DecisionSchema, OpenedSchema or MarkedSchema; unknown keys are left aside.
fn valid(f: &Map<String, Value>) -> bool {
    let string = |v: &Value| crate::shared::formats::js_json::units(v).is_some();
    // z.number(): a finite number, -0 too.
    let number = |v: &Value| crate::shared::formats::js_json::num(v).is_some_and(f64::is_finite);
    let text = |k: &str| f.get(k).is_some_and(string);
    let nullable = |k: &str| f.get(k).is_some_and(|v| string(v) || v.is_null());
    let optional = |k: &str, ok: &dyn Fn(&Value) -> bool| f.get(k).is_none_or(ok);
    let one_of = |k: &str, set: &[&str]| {
        f.get(k)
            .and_then(Value::as_str)
            .is_some_and(|v| set.contains(&v))
    };
    let at = f
        .get("at")
        .and_then(Value::as_str)
        .is_some_and(crate::shared::formats::schema::iso_datetime);
    if !text("id") || !at || !nullable("project") {
        return false;
    }
    match f.get("status").and_then(Value::as_str) {
        Some("opened") => text("session") && text("note"),
        Some("marked") => {
            nullable("session")
                && text("moment")
                && f.get("mark")
                    .is_some_and(|m| m.is_null() || one_of("mark", &MARKS))
                && ["lesson", "digest", "when", "path", "tool", "failure"]
                    .iter()
                    .all(|key| optional(key, &string))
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
                && optional("margin", &number)
                && optional("probabilities", &|p| {
                    crate::shared::formats::js_json::entries(p)
                        .is_some_and(|m| m.values().all(number))
                })
                && optional("latencyMs", &number)
                && optional("note", &string)
                && optional("repeat", &|r| r == true)
                && optional("reason", &string)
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

    fn canon(v: &Value) -> Value {
        match v {
            Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
            Value::Object(map) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                Value::Object(
                    keys.into_iter()
                        .map(|k| (k.clone(), canon(&map[k])))
                        .collect(),
                )
            }
            other => other.clone(),
        }
    }

    /// The fuzz twin against core's decisionLog read: `DECLOG_TWIN=<cases.jsonl>`, each
    /// `[log folder, session filter, project filter, JSON of the entries, keys sorted]`. A read
    /// unsure of a line (None) counts apart, never as an answer.
    #[test]
    #[ignore]
    fn twin_against_core() {
        let path = std::env::var("DECLOG_TWIN").unwrap();
        let (mut ok, mut unsure, mut bad) = (0, 0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (dir, session, project, node): (String, Option<String>, Option<String>, String) =
                serde_json::from_str(line).unwrap();
            let filter = Filter {
                since: None,
                session: session.as_deref(),
                project: project.as_deref(),
            };
            match read(Path::new(&dir), &filter) {
                None => unsure += 1,
                Some(entries) => {
                    let got = crate::shared::formats::js_json::compact(&canon(&Value::Array(
                        entries
                            .into_iter()
                            .map(|e| Value::Object(e.fields))
                            .collect(),
                    )));
                    if got == node {
                        ok += 1;
                    } else {
                        bad.push(format!("{dir}: rust {got} node {node}"));
                    }
                }
            }
        }
        eprintln!(
            "{}",
            serde_json::json!({"ok": ok, "unsure": unsure, "bad": bad.len()})
        );
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(12)]);
    }

    #[test]
    fn lines_as_entry_schema_reads_them() {
        let ok = |l: &str| parse(l).is_some();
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
        assert!(parse("{nope").is_none());
        let lone = r#"{"id":"a","at":"2026-12-01T10:00:00.000Z","session":"s","project":null,"status":"opened","note":"n\ud800"}"#;
        assert_eq!(
            crate::shared::formats::js_json::compact(&parse(lone).unwrap()["note"]),
            r#""n\ud800""#
        );
        assert!(month("2026-12.jsonl") && !month("2026-1.jsonl"));
    }
}
