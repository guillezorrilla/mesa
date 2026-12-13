//! Log entries (logs/parse.ts): what a local server printed, one entry per logged event, read
//! from Spring Boot's console line, Rails' (Ruby's Logger), a JSON line, or any other line; how
//! an entry prints (`entryText`); and the request ids a message names (tokens.ts
//! `requestIds`). The regexes are matched by hand, as JS reads them: `\s` is JS's white space,
//! `\d` and `\w` ASCII, `.` anything but a line terminator.

use serde_json::{Map, Value, json};

use crate::schema::is_js_space;

/// parse.ts `LOG_LEVELS`, most severe first.
pub const LEVELS: [&str; 4] = ["error", "warn", "info", "debug"];
/// How many UTF-16 units of a line the patterns read (`MATCHED`).
const MATCHED: usize = 4096;

const SPRING_LEVELS: [&str; 6] = ["TRACE", "DEBUG", "INFO", "WARN", "ERROR", "FATAL"];
const RAILS_LEVELS: [&str; 7] = ["DEBUG", "INFO", "WARN", "ERROR", "FATAL", "ANY", "UNKNOWN"];
const WORDS: [&str; 7] = [
    "ERROR", "FATAL", "WARN", "WARNING", "INFO", "DEBUG", "TRACE",
];

/// One raw line, and the time its source stamped it with (`RawLine`).
pub struct RawLine {
    pub text: String,
    pub time: Option<String>,
}

fn is_term(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The JS white space starting at byte `at` of `s`: where it ends.
fn spaces(s: &str, at: usize) -> usize {
    s[at..]
        .char_indices()
        .find(|(_, c)| !is_js_space(*c))
        .map_or(s.len(), |(i, _)| at + i)
}

fn digits(s: &str, at: usize) -> usize {
    at + s[at..].bytes().take_while(u8::is_ascii_digit).count()
}

/// The first `MATCHED` UTF-16 units of `text`; a pair the cut splits leaves its high half,
/// which every pattern here reads as U+FFFF would (not a space, a digit, a word character or a
/// line end), so it stands in for it, at the byte where that character starts in `text`.
fn head(text: &str) -> std::borrow::Cow<'_, str> {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        units += c.len_utf16();
        if units > MATCHED {
            return if units - c.len_utf16() < MATCHED {
                format!("{}\u{ffff}", &text[..i]).into()
            } else {
                text[..i].into()
            };
        }
    }
    text.into()
}

/// parse.ts `TIME` at byte `at`: where it ends. Taken whole, as a shorter match always leaves
/// a character that no pattern after it reads.
fn time_end(s: &str, at: usize) -> Option<usize> {
    let b = s.as_bytes();
    let shape = b"dddd-dd-dd?dd:dd:dd";
    for (i, want) in shape.iter().enumerate() {
        let c = *b.get(at + i)?;
        let fits = match want {
            b'd' => c.is_ascii_digit(),
            b'?' => c == b'T' || c == b' ',
            w => c == *w,
        };
        if !fits {
            return None;
        }
    }
    let mut end = at + shape.len();
    if matches!(b.get(end), Some(b'.' | b',')) && b.get(end + 1).is_some_and(u8::is_ascii_digit) {
        end = digits(s, end + 1);
    }
    let two = |i: usize| {
        b.get(i).is_some_and(u8::is_ascii_digit) && b.get(i + 1).is_some_and(u8::is_ascii_digit)
    };
    match b.get(end) {
        Some(b'Z') => end += 1,
        Some(b'+' | b'-') if two(end + 1) => {
            if b.get(end + 3) == Some(&b':') && two(end + 4) {
                end += 6;
            } else if two(end + 3) {
                end += 5;
            }
        }
        _ => {}
    }
    Some(end)
}

/// `(.*)$` from byte `at`: no line terminator after it.
fn rest_plain(s: &str, at: usize) -> bool {
    !s[at..].contains(is_term)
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

/// `SPRING` on `h`: its time, level, logger and where the message starts.
fn spring(h: &str) -> Option<(&str, &str, &str, usize)> {
    let t = time_end(h, 0)?;
    let at = spaces(h, t);
    if at == t {
        return None;
    }
    let level = SPRING_LEVELS.iter().find(|l| h[at..].starts_with(**l))?;
    let after = at + level.len();
    let at = spaces(h, after);
    let n = digits(h, at);
    if at == after || n == at {
        return None;
    }
    let at = spaces(h, n);
    if at == n || !h[at..].starts_with("---") {
        return None;
    }
    let at3 = at + 3;
    let at = spaces(h, at3);
    if at == at3 {
        return None;
    }
    // `(?:\[[^\]]*\]\s*)*`: the most bracket groups first, then fewer.
    let mut starts = vec![at];
    let mut p = at;
    while h[p..].starts_with('[') {
        let Some(close) = h[p + 1..].find(']') else {
            break;
        };
        p = spaces(h, p + 1 + close + 1);
        starts.push(p);
    }
    starts.into_iter().rev().find_map(|p| {
        let end = h[p..]
            .char_indices()
            .find(|(_, c)| is_js_space(*c))
            .map(|(i, _)| p + i)?;
        let colon = spaces(h, end);
        if end == p || !h[colon..].starts_with(':') {
            return None;
        }
        let one = h[colon + 1..].chars().next().filter(|c| is_js_space(*c))?;
        let message = colon + 1 + one.len_utf8();
        rest_plain(h, message).then(|| (&h[..t], *level, &h[p..end], message))
    })
}

/// `RAILS` on `h`: its time, level, logger and where the message starts.
fn rails(h: &str) -> Option<(&str, &str, &str, usize)> {
    let b = h.as_bytes();
    if !b"DIWEFAU".contains(b.first()?) || !h[1..].starts_with(", [") {
        return None;
    }
    let t = time_end(h, 4)?;
    let mut at = t;
    let sp = spaces(h, t);
    if sp > t && b.get(sp) == Some(&b'#') && b.get(sp + 1).is_some_and(u8::is_ascii_digit) {
        at = digits(h, sp + 1);
    }
    if b.get(at) != Some(&b']') {
        return None;
    }
    let lv = spaces(h, at + 1);
    if lv == at + 1 {
        return None;
    }
    let level = RAILS_LEVELS.iter().find(|l| h[lv..].starts_with(**l))?;
    let after = lv + level.len();
    let dash = spaces(h, after);
    if dash == after || !h[dash..].starts_with("--") {
        return None;
    }
    let name = spaces(h, dash + 2);
    if name == dash + 2 {
        return None;
    }
    let colon = name + h[name..].find(':')?;
    let mut message = colon + 1;
    if let Some(c) = h[message..].chars().next().filter(|c| is_js_space(*c)) {
        message += c.len_utf8();
    }
    rest_plain(h, message).then(|| (&h[4..t], *level, &h[name..colon], message))
}

/// `LEADING_TIME`: the time a plain line starts with.
fn leading_time(h: &str) -> Option<&str> {
    let at = usize::from(h.starts_with('['));
    let t = time_end(h, at)?;
    let after = t + usize::from(h[t..].starts_with(']'));
    (spaces(h, after) > after).then(|| &h[at..t])
}

/// `LEVEL_WORD`: the first level word on word bounds.
fn level_word(h: &str) -> Option<&'static str> {
    let b = h.as_bytes();
    (0..b.len()).find_map(|i| {
        if i > 0 && is_word(b[i - 1]) {
            return None;
        }
        WORDS.iter().copied().find(|w| {
            b[i..].starts_with(w.as_bytes()) && !b.get(i + w.len()).is_some_and(|c| is_word(*c))
        })
    })
}

/// `LEADING_LEVEL`: the level word a line starts with, and where what follows it starts.
fn leading_level(h: &str) -> Option<(&'static str, usize)> {
    let at = usize::from(h.starts_with('['));
    WORDS.iter().copied().find_map(|w| {
        if !h[at..].starts_with(w) {
            return None;
        }
        let mut p = at + w.len();
        p += usize::from(h[p..].starts_with(']'));
        p += usize::from(h[p..].starts_with(':'));
        let end = spaces(h, p);
        (end > p).then_some((w, end))
    })
}

/// `STACK`: a line that belongs to the entry before it.
fn stack_line(h: &str) -> bool {
    let sp = spaces(h, 0);
    let rest = &h[sp..];
    if sp > 0 && (rest.starts_with("at") && rest[2..].starts_with(is_js_space)) {
        return true;
    }
    if rest.starts_with("Caused by:") || rest.starts_with("Suppressed:") {
        return true;
    }
    if sp > 0
        && let Some(n) = rest.strip_prefix("... ")
    {
        let d = n.bytes().take_while(u8::is_ascii_digit).count();
        if d > 0
            && let Some(tail) = n[d..].strip_prefix(' ')
            && (tail.starts_with("more") || tail.starts_with("common frames omitted"))
        {
            return true;
        }
    }
    // `([a-z_$][\w$]*\.)+[\w$]*(Exception|Error|Throwable)\b` from the start.
    let b = h.as_bytes();
    let ident = |c: u8| is_word(c) || c == b'$';
    let mut ends = Vec::new();
    let mut p = 0;
    while b
        .get(p)
        .is_some_and(|c| c.is_ascii_lowercase() || *c == b'_' || *c == b'$')
    {
        let q = p + b[p..].iter().take_while(|c| ident(**c)).count();
        if b.get(q) != Some(&b'.') {
            break;
        }
        p = q + 1;
        ends.push(p);
    }
    ends.into_iter().any(|p| {
        let run = p + b[p..].iter().take_while(|c| ident(**c)).count();
        (p..=run).any(|j| {
            ["Exception", "Error", "Throwable"].iter().any(|w| {
                h.is_char_boundary(j)
                    && h[j..].starts_with(w)
                    && !b.get(j + w.len()).is_some_and(|c| is_word(*c))
            })
        })
    })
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
    let Some(Value::Object(line)) = crate::js_json::parse(text)? else {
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
            json!(crate::cloud_query::iso(ms.trunc() as i64)?)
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

/// `entryOf`: one line as an entry.
fn entry_of(line: &RawLine) -> Option<Value> {
    let text = &line.text;
    let h = head(text);
    let stamped = || line.time.as_ref().map_or(Value::Null, |t| json!(t));
    if let Some((time, level, logger, at)) = spring(&h) {
        return Some(entry(
            json!(time),
            word_level(level),
            text.get(at..)?,
            json!(logger),
            Value::Null,
        ));
    }
    if let Some((time, level, logger, at)) = rails(&h) {
        let logger = crate::schema::js_trim(logger);
        let logger = if logger.is_empty() {
            Value::Null
        } else {
            json!(logger)
        };
        return Some(entry(
            json!(time),
            word_level(level),
            text.get(at..)?,
            logger,
            Value::Null,
        ));
    }
    if let Some(mut found) = json_entry(text)? {
        if found["time"].is_null() {
            found["time"] = stamped();
        }
        return Some(found);
    }
    let time = leading_time(&h).map_or_else(stamped, |t| json!(t));
    let level = level_word(&h).map_or(Value::Null, word_level);
    let message = match leading_level(&h) {
        Some((w, end)) if word_level(w) == level => text.get(end..)?,
        _ => text.as_str(),
    };
    Some(entry(time, level, message, Value::Null, Value::Null))
}

/// `parseLog`: `lines` as entries, oldest first, a stack line folded into the entry before it
/// and blank lines dropped.
pub fn parse_log(lines: &[RawLine]) -> Option<Vec<Value>> {
    let mut entries: Vec<Value> = Vec::new();
    for line in lines {
        if crate::schema::js_trim(&line.text).is_empty() {
            continue;
        }
        if let Some(last) = entries.last_mut()
            && stack_line(&head(&line.text))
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
    let b = message.as_bytes();
    let lower = message.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let bound = (i == 0 || !is_word(b[i - 1])) && is_word(b[i]);
        if let Some((id, end)) = bound.then(|| request_at(&lower, message, i)).flatten() {
            found.push(id);
            i = end;
        } else {
            i += 1;
        }
    }
    found
}

/// `REQUEST` at byte `i` (`lower` is `message` in ASCII lower case): the id, and where the match ends.
fn request_at(lower: &str, message: &str, i: usize) -> Option<(String, usize)> {
    let s = &lower[i..];
    let sep = |s: &str| usize::from(s.starts_with('-') || s.starts_with('_'));
    let mut ends = Vec::new();
    for word in ["request", "req", "trace", "correlation"] {
        if let Some(rest) = s.strip_prefix(word) {
            let n = sep(rest);
            if rest[n..].starts_with("id") {
                ends.push(word.len() + n + 2);
            }
        }
    }
    if s.starts_with("x-request-id") {
        ends.push(12);
    }
    let b = message.as_bytes();
    ends.into_iter().find_map(|k| {
        let mut p = i + k;
        p += usize::from(matches!(b.get(p), Some(b'"' | b'\'')));
        p = spaces(message, p);
        if !matches!(b.get(p), Some(b'=' | b':')) {
            return None;
        }
        p = spaces(message, p + 1);
        if matches!(b.get(p), Some(b'"' | b'\''))
            && b.get(p + 1).is_some_and(u8::is_ascii_alphanumeric)
        {
            p += 1;
        }
        if !b.get(p).is_some_and(u8::is_ascii_alphanumeric) {
            return None;
        }
        let run = b[p + 1..]
            .iter()
            .take_while(|c| is_word(**c) || **c == b'.' || **c == b'-')
            .count();
        (run >= 2).then(|| (message[p..p + 1 + run].to_owned(), p + 1 + run))
    })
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
        assert!(stack_line("java.lang.IllegalStateException: x") && stack_line("\tat a.B(c)"));
        assert!(!stack_line("java.lang.Foo.BarException") && !stack_line("at x"));
        assert!(spring("2026-12-01 10:00:00 WARN 7 --- [a] [b] : m").is_some_and(|s| s.2 == "[b]"));
    }
}
