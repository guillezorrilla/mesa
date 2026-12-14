//! lib/redact.ts: what Mesa writes never holds a key value, a secret-named field, or the home
//! folder. The one owner of those rules here (`redactText`, `redactPayload`, `redactWhole`).

use serde_json::{Map, Value};

/// What a redacted value becomes.
pub const REDACTED: &str = "***";

/// `redactText`: every secret of 4 characters or more replaced by `***`.
pub fn text(text: &str, secrets: &[String]) -> String {
    secrets
        .iter()
        .filter(|s| s.encode_utf16().count() >= 4)
        .fold(text.to_owned(), |t, s| t.replace(s.as_str(), REDACTED))
}

/// The home folder, or its dashed form Claude uses in project folder names, as `~`
/// (`home(?=/|$)|dashed(?=-|$)`).
pub fn home(text: &str, home: &str) -> String {
    if home.is_empty() {
        return text.to_owned();
    }
    let dashed = home.replace('/', "-");
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let after = |n: usize| rest[n..].chars().next();
        if rest.starts_with(home) && matches!(after(home.len()), None | Some('/')) {
            out.push('~');
            rest = &rest[home.len()..];
        } else if rest.starts_with(&dashed) && matches!(after(dashed.len()), None | Some('-')) {
            out.push('~');
            rest = &rest[dashed.len()..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// `redactWhole`: text as it leaves the profile's logs for the vault or an agent, the home folder
/// as `~` and key values as `***`, nothing cut.
pub fn whole(text: &str, home_dir: &str, secrets: &[String]) -> String {
    self::text(&home(text, home_dir), secrets)
}

/// `text.slice(0, max)` in UTF-16 units, `...` after it when it was longer: a JS string, its
/// bridge marker when the cut splits a surrogate pair.
fn cut(text: String, max: usize) -> Value {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    if units.len() <= max {
        return Value::String(text);
    }
    units.truncate(max);
    units.extend("...".encode_utf16());
    ::js_json::string(&units)
}

/// `/token|key|secret|password/i`.
fn secret_key(key: &str) -> bool {
    let key = key.to_lowercase();
    ["token", "key", "secret", "password"]
        .iter()
        .any(|w| key.contains(w))
}

/// `redactPayload(value, home, secrets, max)`: values under a key naming a secret become `***`,
/// as do the key values; the home folder becomes `~`; strings longer than `max` UTF-16 units are
/// cut. Objects keep JavaScript's key order (crate::js_json::object_order).
pub fn payload(value: &Value, home_dir: &str, secrets: &[String], max: Option<usize>) -> Value {
    let text_of = |s: &str| {
        let t = text(&home(s, home_dir), secrets);
        match max {
            Some(max) => cut(t, max),
            None => Value::String(t),
        }
    };
    match value {
        Value::String(s) => text_of(s),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|v| payload(v, home_dir, secrets, max))
                .collect(),
        ),
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in crate::js_json::object_order(map.clone()) {
                let v = if secret_key(&k) {
                    Value::String(REDACTED.into())
                } else {
                    payload(&v, home_dir, secrets, max)
                };
                // shortcut: a key past max units whose cut splits a surrogate pair keeps U+FFFD
                // where JS keeps the half (a serde key is UTF-8); no hook payload has such a key.
                out.insert(crate::js_json::lossy(&text_of(&k)).unwrap_or_default(), v);
            }
            Value::Object(crate::js_json::object_order(out))
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redacts_as_core_does() {
        assert_eq!(
            home("/Users/ab/x -Users-a-y", "/Users/a"),
            "/Users/ab/x ~-y"
        );
        assert_eq!(
            home("/Users/a/x -Users-a-y /Users/ab", "/Users/a"),
            "~/x ~-y /Users/ab"
        );
        let secrets = vec!["sk-1234".to_owned(), "abc".to_owned()];
        let v = json!({"2": 1, "api_key": "x", "text": "use sk-1234 abc", "1": [ "/h/f" ]});
        let out = payload(&v, "/h", &secrets, Some(200));
        assert_eq!(
            crate::js_json::compact(&out),
            r#"{"1":["~/f"],"2":1,"api_key":"***","text":"use *** abc"}"#
        );
        let long = "a".repeat(199) + "\u{1F600}";
        let out = payload(&json!(long), "", &[], Some(200));
        let escape = format!("{}u{}", '\\', "d83d");
        assert_eq!(
            crate::js_json::compact(&out),
            format!("\"{}{escape}...\"", "a".repeat(199))
        );
        assert_eq!(cut("abc".into(), 2), "ab...");
    }
}
