//! Errors grouped as the Logs panel groups them (logs/groups.ts `errorGroups`, error-groups.ts
//! `grouped`): by exception and the project's own top frame (stack.ts `ownFrame`), else by a JSON
//! message's naming fields (json-message.ts), else by normalized message; and Error Reporting's
//! groups met with them by that key (error-merge.ts).

use serde_json::{Map, Value, json};

use crate::logs::cloud::since;
use crate::logs::normalize::{boundary, normalized};
use crate::shared::formats::schema::{is_js_space, js_trim};
use crate::vault::map::clip;

/// Severities a Logs panel level calls `error` (cloud-entry.ts `cloudLevel`).
const ERRORS: [&str; 4] = ["EMERGENCY", "ALERT", "CRITICAL", "ERROR"];
const FRAMEWORK: [&str; 13] = [
    "org.springframework.",
    "java.",
    "javax.",
    "jdk.",
    "sun.",
    "jakarta.",
    "org.apache.",
    "io.netty.",
    "kotlin.",
    "kotlinx.",
    "com.fasterxml.",
    "node:",
    "node_modules/",
];
const WHAT: [&str; 4] = ["action", "event", "type", "operation"];
const TEXT: [&str; 3] = ["message", "msg", "error"];

/// A group's name among every project's, as an incident's links give it.
pub fn group_name(project: &str, id: &str) -> String {
    format!("{project} {id}")
}

/// `group_name` of a group read.
pub fn name_of(group: &Value) -> String {
    let text = |key: &str| group[key].as_str().unwrap_or_default();
    group_name(text("project"), text("id"))
}

/// cloud-entry.ts `splitMessage`: the first line, and the rest when there is any.
pub fn split_message(message: &str) -> (&str, Option<&str>) {
    match message.split_once('\n') {
        None => (message, None),
        Some((head, rest)) => (head, (!rest.is_empty()).then_some(rest)),
    }
}

fn ident(c: char) -> bool {
    crate::logs::normalize::word(c) || c == '$'
}

/// `EXCEPTION` (`\b(?:[a-z_$][\w$]*\.)*([A-Z][\w$]*(?:Exception|Error|Throwable))\b`)'s first
/// match's name, found as the regex backtracks: the longest package chain first, the longest name.
fn exception(text: &str) -> Option<String> {
    let s: Vec<char> = text.chars().collect();
    let run = |from: usize| (from..s.len()).find(|k| !ident(s[*k])).unwrap_or(s.len());
    let name_at = |q: usize| -> Option<usize> {
        if !s.get(q)?.is_ascii_uppercase() {
            return None;
        }
        for t in (q + 1..=run(q + 1)).rev() {
            for suffix in ["Exception", "Error", "Throwable"] {
                let end = t + suffix.len();
                if end <= s.len()
                    && s[t..end].iter().copied().eq(suffix.chars())
                    && boundary(&s, end)
                {
                    return Some(end);
                }
            }
        }
        None
    };
    for p in 0..s.len() {
        if !boundary(&s, p) {
            continue;
        }
        let mut starts = vec![p];
        let mut q = p;
        while s
            .get(q)
            .is_some_and(|c| c.is_ascii_lowercase() || *c == '_' || *c == '$')
        {
            let r = run(q + 1);
            if s.get(r) != Some(&'.') {
                break;
            }
            q = r + 1;
            starts.push(q);
        }
        for q in starts.into_iter().rev() {
            if let Some(end) = name_at(q) {
                return Some(s[q..end].iter().collect());
            }
        }
    }
    None
}

/// stack.ts `frameTarget`: what an `at` line calls.
fn frame_target(text: &str) -> Option<&str> {
    let line = text.trim_start_matches(is_js_space);
    let rest = line.strip_prefix("at")?;
    let space = rest.chars().next().filter(|c| is_js_space(*c))?;
    Some(rest[space.len_utf8()..].trim_start_matches(is_js_space))
}

/// stack.ts `location`: a frame's `File.java:88`.
fn location(text: &str) -> Option<String> {
    let (open, close) = (text.rfind('(')?, text.rfind(')')?);
    if close < open {
        return None;
    }
    let mut parts = text[open + 1..close].split(':');
    let (path, line) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let file = &path[path.rfind(['/', '\\']).map_or(0, |at| at + 1)..];
    (!file.is_empty() && !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("{file}:{line}"))
}

/// stack.ts `isFramework`: a frame in a framework's or the runtime's code.
fn framework(t: &str) -> bool {
    FRAMEWORK
        .iter()
        .any(|p| t.starts_with(p) || t.contains(&format!("({p}")) || t.contains(&format!("/{p}")))
}

/// stack.ts `ownFrame`: where the first frame of the project's own code is.
fn own_frame(stack: Option<&str>) -> Option<String> {
    let own = stack?
        .split('\n')
        .find(|line| frame_target(line).is_some_and(|t| !framework(t)))?;
    location(own)
}

/// stack.ts `ELIDED`: Java's `... 23 more` and `... 5 common frames omitted`.
fn elided(line: &str) -> bool {
    let rest = line.trim_start_matches(is_js_space);
    let Some(rest) = rest.strip_prefix("... ") else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let tail = rest[digits..].strip_prefix(' ').unwrap_or("");
    let tail = tail
        .strip_prefix("more")
        .or_else(|| tail.strip_prefix("common frames omitted"));
    digits > 0 && tail.is_some_and(|t| t.chars().all(is_js_space))
}

/// stack.ts `foldedMessage`: the first line cut at `head_limit` and a stack it carries folded
/// (`foldStack`): its exception lines, the project's own frames, each `Caused by:` with its first
/// own frame, each run of dropped frames one `... N frames` line; a message with no frame is cut.
pub fn folded_message(message: &str, head_limit: usize) -> String {
    let clip = crate::vault::map::clip;
    let Some((head, stack)) = message.split_once('\n') else {
        return clip(message, head_limit);
    };
    if !stack.split('\n').any(|l| frame_target(l).is_some()) {
        return clip(message, head_limit);
    }
    let (mut cause, mut cause_frame) = (false, false);
    let mut out: Vec<String> = Vec::new();
    let mut dropped = 0;
    let flush = |out: &mut Vec<String>, dropped: &mut usize| {
        if *dropped > 0 {
            let s = if *dropped == 1 { "" } else { "s" };
            out.push(format!("    ... {dropped} frame{s}"));
        }
        *dropped = 0;
    };
    for line in stack.split('\n').filter(|l| !elided(l)) {
        let keep = match frame_target(line) {
            None => {
                cause = line
                    .trim_start_matches(is_js_space)
                    .starts_with("Caused by:");
                cause_frame = false;
                true
            }
            Some(target) => {
                let keep = !framework(target) && !(cause && cause_frame);
                if keep {
                    cause_frame = cause;
                }
                keep
            }
        };
        if keep {
            flush(&mut out, &mut dropped);
            out.push(line.to_owned());
        } else {
            dropped += 1;
        }
    }
    flush(&mut out, &mut dropped);
    format!("{}\n{}", clip(head, head_limit), out.join("\n"))
}

/// json-message.ts `jsonObject`: `None` when the message is no JSON object.
fn json_object(message: &str) -> Option<Map<String, Value>> {
    let trimmed = js_trim(message);
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return None;
    }
    match crate::shared::formats::js_json::parse(trimmed).flatten() {
        Some(Value::Object(map)) => Some(map),
        _ => None,
    }
}

/// json-message.ts `text`: a string field with words, at most `max` long, trimmed.
fn field(json: &Map<String, Value>, key: &str, max: usize) -> Option<String> {
    let value = json.get(key)?.as_str()?;
    let trimmed = js_trim(value);
    (!trimmed.is_empty() && value.encode_utf16().count() <= max).then(|| trimmed.to_owned())
}

/// json-message.ts `jsonTitle`.
fn json_title(json: &Map<String, Value>) -> Option<String> {
    let what = WHAT.iter().find_map(|k| field(json, k, 80));
    let said = TEXT.iter().find_map(|k| field(json, k, 300));
    let title: Vec<String> = [what, said].into_iter().flatten().collect();
    (!title.is_empty()).then(|| title.join(": "))
}

/// json-message.ts `jsonKey`.
fn json_key(json: &Map<String, Value>) -> String {
    let named: Vec<String> = WHAT
        .iter()
        .chain(TEXT.iter())
        .filter_map(|k| field(json, k, 300).map(|v| format!("{k}={}", normalized(&v))))
        .collect();
    if !named.is_empty() {
        return named.join(" ");
    }
    let mut keys: Vec<&String> = json.keys().collect();
    keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    keys.iter()
        .map(|k| k.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

/// An error message's group key and title, as groups.ts makes them.
fn keyed(message: &str) -> (String, String) {
    let (head, stack) = split_message(message);
    let named = exception(stack.unwrap_or(""))
        .or_else(|| exception(head))
        .map(|t| match own_frame(stack) {
            Some(frame) => format!("{t} at {frame}"),
            None => t,
        });
    if let Some(named) = named {
        return (named.clone(), named);
    }
    match json_object(head) {
        Some(json) => (
            format!("json:{}", json_key(&json)),
            json_title(&json).unwrap_or_else(|| head.to_owned()),
        ),
        None => (format!("message:{}", normalized(head)), head.to_owned()),
    }
}

/// error-merge.ts `keyOf`: a message's group key.
pub fn key_of(message: &str) -> String {
    keyed(message).0
}

/// A group made from the logs, and its own entries newest first.
pub type Made = (Value, Vec<Value>);

/// error-groups.ts `grouped`: the errors among `entries` (newest first) grouped, most first.
/// Entries are cloud_entry's, whose severity, message and time are strings.
pub fn grouped(project: &str, entries: &[Value]) -> Vec<Made> {
    struct Group {
        key: String,
        title: String,
        last: String,
        members: Vec<usize>,
    }
    let oldest: Vec<&Value> = entries.iter().rev().collect();
    let mut groups: Vec<Group> = Vec::new();
    for (i, entry) in oldest.iter().enumerate() {
        if !ERRORS.contains(&entry["severity"].as_str().unwrap_or_default()) {
            continue;
        }
        let (key, title) = keyed(entry["message"].as_str().unwrap_or_default());
        let mut group = match groups.iter().position(|g| g.key == key) {
            Some(at) => groups.remove(at),
            None => Group {
                key,
                title: String::new(),
                last: String::new(),
                members: Vec::new(),
            },
        };
        group.title = title;
        group.last = entry["time"].as_str().unwrap_or_default().to_owned();
        group.members.push(i);
        // Moved last, as core re-inserts it: the order is each group's newest entry.
        groups.push(group);
    }
    let mut made = Vec::new();
    for group in groups {
        let own: Vec<Value> = group
            .members
            .iter()
            .rev()
            .map(|i| oldest[*i].clone())
            .collect();
        let mut services: Vec<&str> = Vec::new();
        for i in &group.members {
            if let Some(s) = oldest[*i]["service"].as_str().filter(|s| !s.is_empty())
                && !services.contains(&s)
            {
                services.push(s);
            }
        }
        let made_group = json!({
            "project": project,
            "id": group.key,
            "message": group.title,
            "sample": clip(own[0]["message"].as_str().unwrap_or_default(), 4000),
            "count": group.members.len(),
            "firstSeen": oldest[group.members[0]]["time"],
            "lastSeen": group.last,
            "services": services,
            "badge": null,
            "source": "logs",
            "samples": own[..own.len().min(5)],
        });
        made.push((made_group, own));
    }
    made.sort_by(|a, b| b.0["count"].as_u64().cmp(&a.0["count"].as_u64()));
    made
}

/// A group's key as error-merge.ts matches it: its sample's, else its message's.
pub fn group_key(group: &Value) -> String {
    let sample = group["sample"].as_str().unwrap_or_default();
    key_of(if sample.is_empty() {
        group["message"].as_str().unwrap_or_default()
    } else {
        sample
    })
}

/// error-merge.ts `withReported`: the logs' groups with Error Reporting's badge, id and count.
pub fn with_reported(from_logs: Vec<Value>, reported: &[Value]) -> Vec<Value> {
    let keys: Vec<String> = reported.iter().map(group_key).collect();
    from_logs
        .into_iter()
        .map(|mut group| {
            let known = keys
                .iter()
                .rposition(|k| group["id"] == k.as_str())
                .map(|at| &reported[at]);
            if let Some(known) = known {
                group["badge"] = known["badge"].clone();
                group["reported"] = json!({"id": known["id"], "count": known["count"]});
            }
            group
        })
        .collect()
}

/// error-merge.ts `labelled`: Error Reporting's groups with the services the logs name and
/// their newest entry's time.
pub fn labelled(reported: Vec<Value>, from_logs: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for mut group in reported {
        let key = group_key(&group);
        let seen = from_logs.iter().find(|g| g["id"] == key.as_str());
        let services = match seen {
            Some(seen) if seen["services"].as_array().is_some_and(|s| !s.is_empty()) => {
                seen["services"].clone()
            }
            _ => json!(
                group["services"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|s| !s
                        .as_str()
                        .is_some_and(|s| s.ends_with("_instance") || s.ends_with("_instances")))
                    .collect::<Vec<_>>()
            ),
        };
        group["services"] = services;
        if let Some(seen) = seen {
            let at = |g: &Value| since::date_parse(g["lastSeen"].as_str().unwrap_or_default());
            if let (Some(a), Some(b)) = (at(&group), at(seen))
                && b > a
            {
                group["lastSeen"] = seen["lastSeen"].clone();
            }
        }
        out.push(group);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exceptions_and_frames() {
        assert_eq!(
            exception("x com.a.FooException: y").as_deref(),
            Some("FooException")
        );
        assert_eq!(exception("TypeError: x").as_deref(), Some("TypeError"));
        assert_eq!(exception("MyError$1 here").as_deref(), Some("MyError"));
        assert_eq!(exception("NoErrors here"), None);
        let stack = "java.lang.X\n\tat org.springframework.A.b(A.java:1)\n\tat com.shop.Dock.moor(Dock.java:42)";
        assert_eq!(own_frame(Some(stack)).as_deref(), Some("Dock.java:42"));
        assert_eq!(
            keyed("boom IllegalStateException\n  at src/dock.ts (src/dock.ts:88:31)").0,
            "IllegalStateException at dock.ts:88"
        );
        assert_eq!(
            keyed(r#"{"event":"pay","error":"code 42"}"#),
            ("json:event=pay error=code #".into(), "pay: code 42".into())
        );
        assert_eq!(keyed(r#" {"b":1,"a":2} "#).0, "json:a,b");
    }
}
