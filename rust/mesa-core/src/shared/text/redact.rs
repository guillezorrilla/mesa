//! lib/redact.ts: what Mesa writes never holds a key value, a secret-named field, or the home
//! folder. The one owner of those rules here (`redactText`, `redactPayload`, `redactWhole`).

use std::path::{Path, PathBuf};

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

/// The file that `path`, as `payload` keeps it, names: `home` undone in both its forms. None for one
/// that was cut or had a key value in it.
pub fn kept_path(path: &str, home: &str) -> Option<PathBuf> {
    if path.ends_with("...") || path.contains(REDACTED) {
        return None;
    }
    let dashed = home.replace('/', "-");
    let path = path
        .replace("/~-", &format!("/{dashed}-"))
        .replace("/~/", &format!("/{dashed}/"));
    Some(match path.strip_prefix("~/") {
        Some(rest) => Path::new(home).join(rest),
        None => path.into(),
    })
}

/// `redactWhole`: text as it leaves the profile's logs for the vault or an agent, the home folder
/// as `~` and key values as `***`, nothing cut.
pub fn whole(text: &str, home_dir: &str, secrets: &[String]) -> String {
    self::text(&home(text, home_dir), secrets)
}

/// `redactWhole` of a JS string (crate::shared::formats::js_json::units): a lone surrogate is in no match (a home
/// folder or a key is well-formed) and stops the home folder's lookahead as a character other than
/// `/` or `-` does.
pub fn whole_js(v: &Value, home_dir: &str, secrets: &[String]) -> Value {
    let Some(units) = crate::shared::formats::js_json::units(v) else {
        return v.clone();
    };
    let mut out: Vec<u16> = Vec::new();
    let mut seg = String::new();
    let flush = |seg: &mut String, out: &mut Vec<u16>, last: bool| {
        // A NUL after a cut segment stands for the lone surrogate there.
        let homed = if last {
            home(seg, home_dir)
        } else {
            let h = home(&format!("{seg}\0"), home_dir);
            h[..h.len() - 1].to_owned()
        };
        out.extend(text(&homed, secrets).encode_utf16());
        seg.clear();
    };
    for c in char::decode_utf16(units) {
        match c {
            Ok(c) => seg.push(c),
            Err(e) => {
                flush(&mut seg, &mut out, false);
                out.push(e.unpaired_surrogate());
            }
        }
    }
    flush(&mut seg, &mut out, true);
    crate::shared::formats::js_json::string(&out)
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
/// as do the key values; the home folder becomes `~`; a string ends where it quotes Slack's words, and
/// one longer than `max` UTF-16 units is cut. Objects keep JavaScript's key order (crate::shared::formats::js_json::object_order).
pub fn payload(value: &Value, home_dir: &str, secrets: &[String], max: Option<usize>) -> Value {
    let text_of = |s: &str| {
        let s = crate::shared::text::untrusted::before_slack(s);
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
            for (k, v) in crate::shared::formats::js_json::object_order(map.clone()) {
                let v = if secret_key(&k) {
                    Value::String(REDACTED.into())
                } else {
                    payload(&v, home_dir, secrets, max)
                };
                let key = crate::shared::formats::js_json::units(&text_of(&k)).unwrap_or_default();
                out.insert(crate::shared::formats::js_json::key_of(&key), v);
            }
            Value::Object(crate::shared::formats::js_json::object_order(out))
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_kept_path_names_its_file_again() {
        for path in [
            "/Users/a/.claude/projects/-Users-a-tides/1.jsonl",
            "/Users/a/.claude/projects/-Users-a/1.jsonl",
            "/Users/a/.codex/sessions/1.jsonl",
            "/tmp/1.jsonl",
        ] {
            let kept = home(path, "/Users/a");
            assert_eq!(kept_path(&kept, "/Users/a"), Some(path.into()), "{kept}");
        }
        assert_eq!(kept_path("~/.claude/proj...", "/Users/a"), None);
        assert_eq!(kept_path("~/***/1.jsonl", "/Users/a"), None);
    }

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
            crate::shared::formats::js_json::compact(&out),
            r#"{"1":["~/f"],"2":1,"api_key":"***","text":"use *** abc"}"#
        );
        let long = "a".repeat(199) + "\u{1F600}";
        let out = payload(&json!(long), "", &[], Some(200));
        let escape = format!("{}u{}", '\\', "d83d");
        assert_eq!(
            crate::shared::formats::js_json::compact(&out),
            format!("\"{}{escape}...\"", "a".repeat(199))
        );
        assert_eq!(cut("abc".into(), 2), "ab...");
        let out = payload(&json!({ long.clone(): 1 }), "", &[], Some(200));
        assert_eq!(
            crate::shared::formats::js_json::compact(&out),
            format!("{{\"{}{escape}...\":1}}", "a".repeat(199))
        );
        // '/h' + lone + '/h/x sk-1234' with home /h: the first is followed by no / or end.
        let mut units: Vec<u16> = "/h".encode_utf16().collect();
        units.push(0xd800);
        units.extend("/h/x sk-1234".encode_utf16());
        let out = whole_js(
            &crate::shared::formats::js_json::string(&units),
            "/h",
            &secrets,
        );
        let mut want: Vec<u16> = "/h".encode_utf16().collect();
        want.push(0xd800);
        want.extend("~/x ***".encode_utf16());
        assert_eq!(crate::shared::formats::js_json::units(&out), Some(want));
    }
}
