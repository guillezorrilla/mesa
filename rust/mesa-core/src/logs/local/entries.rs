//! Log entries (logs/parse.ts): what a local server printed, one entry per logged event, read
//! from Spring Boot's console line, Rails' (Ruby's Logger), a JSON line, or any other line; how
//! an entry prints (`entryText`); and the request ids a message names (tokens.ts
//! `requestIds`). Core's regexes run as JavaScript runs them (shared/text/js_regex.rs).

use std::sync::LazyLock;

use serde_json::{Map, Value, json};

use crate::shared::text::js_regex::JsRegex;

/// parse.ts `LOG_LEVELS`, most severe first.
pub const LEVELS: [&str; 4] = ["error", "warn", "info", "debug"];
/// How many UTF-16 units of a line the patterns read (`MATCHED`).
const MATCHED: usize = 4096;

const TIME: &str = r"\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d(?:[.,]\d+)?(?:Z|[+-]\d\d:?\d\d)?";
static SPRING: LazyLock<JsRegex> = LazyLock::new(|| {
    JsRegex::new(
        &format!(
            r"^({TIME})\s+(TRACE|DEBUG|INFO|WARN|ERROR|FATAL)\s+\d+\s+---\s+(?:\[[^\]]*\]\s*)*(\S+)\s+:\s(.*)$"
        ),
        "",
    )
});
static RAILS: LazyLock<JsRegex> = LazyLock::new(|| {
    JsRegex::new(
        &format!(
            r"^[DIWEFAU], \[({TIME})(?:\s+#\d+)?\]\s+(DEBUG|INFO|WARN|ERROR|FATAL|ANY|UNKNOWN)\s+--\s+([^:]*):\s?(.*)$"
        ),
        "",
    )
});
static LEADING_TIME: LazyLock<JsRegex> =
    LazyLock::new(|| JsRegex::new(&format!(r"^\[?({TIME})\]?\s+"), ""));
static LEVEL_WORD: LazyLock<JsRegex> =
    LazyLock::new(|| JsRegex::new(r"\b(ERROR|FATAL|WARN|WARNING|INFO|DEBUG|TRACE)\b", ""));
static LEADING_LEVEL: LazyLock<JsRegex> = LazyLock::new(|| {
    JsRegex::new(
        r"^\[?(ERROR|FATAL|WARN|WARNING|INFO|DEBUG|TRACE)\]?:?\s+",
        "",
    )
});
static STACK: LazyLock<JsRegex> = LazyLock::new(|| {
    JsRegex::new(
        r"^(\s+at\s|\s*Caused by:|\s*Suppressed:|\s+\.\.\. \d+ (more|common frames omitted)|([a-z_$][\w$]*\.)+[\w$]*(Exception|Error|Throwable)\b)",
        "",
    )
});
/// tokens.ts `REQUEST`.
static REQUEST: LazyLock<JsRegex> = LazyLock::new(|| {
    JsRegex::new(
        r#"\b(?:req(?:uest)?[-_]?id|trace[-_]?id|x-request-id|correlation[-_]?id)["']?\s*[=:]\s*["']?([A-Za-z0-9][\w.-]{2,})"#,
        "gi",
    )
});

/// One raw line, and the time its source stamped it with (`RawLine`).
pub struct RawLine {
    pub text: String,
    pub time: Option<String>,
}

/// `levelOf`: a level as a logger names it, or pino's number; `None` where JS finds one of
/// Object.prototype's names (`constructor`, `__proto__`), which the original reads its own way.
fn level_of(value: Option<&Value>) -> Option<Value> {
    Some(match value {
        Some(Value::Number(n)) => {
            let n = n.as_f64()?;
            [
                (50.0, "error"),
                (40.0, "warn"),
                (30.0, "info"),
                (10.0, "debug"),
            ]
            .iter()
            .find(|(floor, _)| n >= *floor)
            .map_or(Value::Null, |(_, l)| json!(l))
        }
        Some(Value::String(s)) => {
            let word = s.to_lowercase();
            if word == "constructor" || word == "__proto__" {
                return None;
            }
            json!(match word.as_str() {
                "fatal" | "error" | "err" | "severe" | "critical" | "alert" | "emergency" =>
                    "error",
                "warn" | "warning" => "warn",
                "info" | "notice" => "info",
                "debug" | "trace" => "debug",
                _ => return Some(Value::Null),
            })
        }
        _ => Value::Null,
    })
}

fn word_level(word: &str) -> Value {
    level_of(Some(&json!(word))).unwrap_or(Value::Null)
}

fn entry(time: Value, level: Value, message: &str, logger: Value, stack: Value) -> Value {
    json!({"time": time, "level": level, "message": message, "logger": logger, "stack": stack})
}

/// `a ?? b` over a JSON object's fields: the first that is there and not null.
fn first<'a>(line: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .find_map(|k| line.get(*k).filter(|v| !v.is_null()))
}

/// `jsonEntry`: `Some(None)` for a line that is no JSON entry; `None` where JS could read it
/// apart (js_json::parse) or its time throws.
fn json_entry(text: &str) -> Option<Option<Value>> {
    if !text.starts_with('{') {
        return Some(None);
    }
    let Some(Value::Object(line)) = crate::shared::formats::js_json::parse(text)? else {
        return Some(None);
    };
    let Some(Value::String(message)) = first(&line, &["message", "msg", "event"]) else {
        return Some(None);
    };
    let level = match first(&line, &["severity"]) {
        Some(v) => Some(v),
        None => line.get("level"),
    };
    let Some(level) = level else {
        return Some(None);
    };
    let time = match first(&line, &["time", "timestamp", "@timestamp", "ts"]) {
        Some(Value::String(s)) => json!(s),
        Some(Value::Number(n)) => {
            let n = n.as_f64()?;
            let ms = if n < 1e12 { n * 1000.0 } else { n };
            // `new Date(ms).toISOString()` throws past its range: the original's.
            if !(-8.64e15..=8.64e15).contains(&ms) {
                return None;
            }
            json!(crate::logs::cloud::since::iso(ms.trunc() as i64)?)
        }
        _ => Value::Null,
    };
    let stack = match first(&line, &["stack", "stack_trace", "stacktrace"]) {
        Some(Value::String(s)) if !s.is_empty() => json!(s),
        _ => Value::Null,
    };
    let logger = match first(&line, &["logger", "logger_name"]) {
        Some(Value::String(s)) => json!(s),
        _ => Value::Null,
    };
    Some(Some(entry(
        time,
        level_of(Some(level))?,
        message,
        logger,
        stack,
    )))
}

/// `entryOf`: one line as an entry, its patterns run on its first `MATCHED` units.
fn entry_of(line: &RawLine) -> Option<Value> {
    let units: Vec<u16> = line.text.encode_utf16().collect();
    let h = &units[..units.len().min(MATCHED)];
    let stamped = || line.time.as_ref().map_or(Value::Null, |t| json!(t));
    // `restFrom`: the whole text from where the last group starts.
    let from = |at: usize| String::from_utf16(&units[at..]).ok();
    let last = |e: &crate::shared::text::js_regex::Exec| {
        e.groups.last().cloned().flatten().map_or(0, |r| r.start)
    };
    if let Some(e) = SPRING.exec(h) {
        let message = from(last(&e))?;
        return Some(entry(
            json!(e.text(1)),
            word_level(&e.text(2)?),
            &message,
            json!(e.text(3)),
            Value::Null,
        ));
    }
    if let Some(e) = RAILS.exec(h) {
        let logger = e.text(3).unwrap_or_default();
        let logger = crate::shared::formats::schema::js_trim(&logger);
        let logger = if logger.is_empty() {
            Value::Null
        } else {
            json!(logger)
        };
        let message = from(last(&e))?;
        return Some(entry(
            json!(e.text(1)),
            word_level(&e.text(2)?),
            &message,
            logger,
            Value::Null,
        ));
    }
    if let Some(mut found) = json_entry(&line.text)? {
        if found["time"].is_null() {
            found["time"] = stamped();
        }
        return Some(found);
    }
    let time = LEADING_TIME
        .exec(h)
        .and_then(|e| e.text(1))
        .map_or_else(stamped, |t| json!(t));
    let level = LEVEL_WORD
        .exec(h)
        .and_then(|e| e.text(1))
        .map_or(Value::Null, |w| word_level(&w));
    let message = match LEADING_LEVEL.exec(h) {
        Some(e) if word_level(&e.text(1)?) == level => from(e.groups[0].clone()?.end)?,
        _ => line.text.clone(),
    };
    Some(entry(time, level, &message, Value::Null, Value::Null))
}

/// `parseLog`: `lines` as entries, oldest first, a stack line folded into the entry before it
/// and blank lines dropped.
pub fn parse_log(lines: &[RawLine]) -> Option<Vec<Value>> {
    let mut entries: Vec<Value> = Vec::new();
    for line in lines {
        if crate::shared::formats::schema::js_trim(&line.text).is_empty() {
            continue;
        }
        let head: Vec<u16> = line.text.encode_utf16().take(MATCHED).collect();
        if let Some(last) = entries.last_mut()
            && STACK.exec(&head).is_some()
        {
            last["stack"] = json!(match last["stack"].as_str() {
                Some(s) => format!("{s}\n{}", line.text),
                None => line.text.clone(),
            });
            continue;
        }
        entries.push(entry_of(line)?);
    }
    Some(entries)
}

/// `atLeast`: whether `entry` is at `level` or more severe.
pub fn at_least(entry: &Value, level: Option<&str>) -> bool {
    let rank = |l: &str| LEVELS.iter().position(|x| *x == l);
    level.is_none_or(|l| entry["level"].as_str().is_some_and(|e| rank(e) <= rank(l)))
}

/// `entryText`: its time unless the message starts with it, its level unless the message holds
/// the word, the message, and its stack on the lines under.
pub fn entry_text(entry: &Value) -> String {
    let message = entry["message"].as_str().unwrap_or_default();
    let mut parts = Vec::new();
    if let Some(time) = entry["time"]
        .as_str()
        .filter(|t| !t.is_empty() && !message.starts_with(t))
    {
        parts.push(time.to_owned());
    }
    if let Some(level) = entry["level"]
        .as_str()
        .map(str::to_uppercase)
        .filter(|l| !message.contains(l.as_str()))
    {
        parts.push(level);
    }
    if !message.is_empty() {
        parts.push(message.to_owned());
    }
    let line = parts.join(" ");
    match entry["stack"].as_str() {
        Some(stack) => format!("{line}\n{stack}"),
        None => line,
    }
}

/// tokens.ts `requestIds`: the request, trace or correlation ids `message` names, in order.
pub fn request_ids(message: &str) -> Vec<String> {
    let units: Vec<u16> = message.encode_utf16().collect();
    REQUEST
        .find_all(&units)
        .iter()
        .filter_map(|e| e.text(1).filter(|id| !id.is_empty()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_ids_and_stacks() {
        assert_eq!(
            request_ids("a reqId=abc1 x-request-id: \"Q12\" traceid=no"),
            ["abc1", "Q12"]
        );
        assert!(request_ids("myreqId=abc1").is_empty());
        let raw = |t: &str| RawLine {
            text: t.into(),
            time: None,
        };
        let entries = parse_log(&[
            raw("2026-12-01 10:00:00 WARN 7 --- [a] [b] : m"),
            raw("java.lang.IllegalStateException: x"),
            raw("\tat a.B(c)"),
            raw("at x"),
        ])
        .unwrap();
        assert_eq!(entries[0]["logger"], "[b]");
        assert_eq!(
            entries[0]["stack"],
            "java.lang.IllegalStateException: x\n\tat a.B(c)"
        );
        assert_eq!(entries[1]["message"], "at x");
    }

    /// The fuzz twin: `LOGS_TWIN=<cases.jsonl>`, each `{fn, input, expect}` from core's
    /// parseLog, requestIds, normalizedMessage and strictNormalized, written by a node script.
    #[test]
    #[ignore]
    fn twin_against_core() {
        use crate::logs::normalize::{normalized, strict};
        let path = std::env::var("LOGS_TWIN").unwrap();
        let (mut ok, mut none, mut bad) = (0, 0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let case: Value = serde_json::from_str(line).unwrap();
            let text = case["input"].as_str().unwrap_or_default();
            let got = match case["fn"].as_str().unwrap() {
                "requestIds" => Some(json!(request_ids(text))),
                "normalized" => Some(json!(normalized(text))),
                "strict" => Some(json!(strict(text))),
                _ => {
                    let lines: Vec<RawLine> = case["input"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|l| RawLine {
                            text: l.as_str().unwrap().into(),
                            time: None,
                        })
                        .collect();
                    parse_log(&lines).map(|e| json!(e))
                }
            };
            match got {
                None => {
                    none += 1;
                    eprintln!("none: {}", case["input"]);
                }
                Some(v) if v == case["expect"] => ok += 1,
                Some(v) => bad.push(format!(
                    "{} {}: rust {v} core {}",
                    case["fn"], case["input"], case["expect"]
                )),
            }
        }
        eprintln!("{}", json!({"ok": ok, "none": none, "bad": bad.len()}));
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(10)]);
    }
}
