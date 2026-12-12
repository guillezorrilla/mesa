//! sources/connection.ts `connectionStore` and sources.ts' table: the profile's Connections, one
//! Keychain item per source (service `mesa.<profile>.sources`), read as the schema parses them and
//! written as ASCII JSON.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

/// SOURCES: every source's id and label, in SOURCE_IDS' order.
pub const SOURCES: [(&str, &str); 5] = [
    ("atlassian", "Atlassian"),
    ("notion", "Notion"),
    ("clickup", "ClickUp"),
    ("linear", "Linear"),
    ("github", "GitHub"),
];

pub fn label(source: &str) -> &'static str {
    SOURCES
        .iter()
        .find(|(id, _)| *id == source)
        .map_or("", |(_, l)| l)
}

fn service(profile: &str) -> String {
    format!("mesa.{profile}.sources")
}

/// connectionSchema's output (unknown keys dropped, sites one per id); `None` when it fails.
fn parse(raw: &Value) -> Option<Value> {
    let text = |k: &str| raw.get(k).map(|v| v.as_str().map(str::to_owned));
    let mut out = Map::new();
    out.insert("accessToken".into(), json!(text("accessToken")??));
    for key in ["refreshToken", "expiresAt"] {
        if let Some(v) = text(key) {
            out.insert(key.into(), json!(v?));
        }
    }
    let mut sites: Vec<Value> = Vec::new();
    for site in raw.get("sites")?.as_array()? {
        let field = |k: &str| site.get(k)?.as_str().map(str::to_owned);
        let (id, name, url) = (field("id")?, field("name")?, field("url")?);
        if !sites.iter().any(|s| s["id"] == id.as_str()) {
            sites.push(json!({"id": id, "name": name, "url": url}));
        }
    }
    out.insert("sites".into(), Value::Array(sites));
    let status = raw.get("status")?.as_str()?;
    if status != "connected" && status != "needs-reconnect" {
        return None;
    }
    out.insert("status".into(), json!(status));
    Some(Value::Object(out))
}

/// `read`: the source's connection; none when it has none, or one that no longer reads.
pub fn read(profile: &str, source: &str) -> Option<Result<Option<Value>, String>> {
    Some(match crate::keychain::get(&service(profile), source)? {
        Err(message) => Err(message),
        Ok(None) => Ok(None),
        Ok(Some(raw)) => Ok(crate::js_json::parse(&raw)
            .flatten()
            .as_ref()
            .and_then(parse)),
    })
}

/// `asciiJson`: JSON with every character past ASCII escaped, as the Keychain takes it.
pub fn ascii_json(value: &Value) -> String {
    let mut out = String::new();
    for c in crate::js_json::compact(value).chars() {
        if (c as u32) < 0x7f {
            out.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

pub fn write(profile: &str, source: &str, connection: &Value) -> Option<Result<(), String>> {
    crate::keychain::set(&service(profile), source, &ascii_json(connection))
}

/// `remove`: false when the source had no connection.
pub fn remove(profile: &str, source: &str) -> Option<Result<bool, String>> {
    crate::keychain::delete(&service(profile), source)
}

/// `notConnectedError`.
pub fn not_connected(json: bool, source: &str) -> ExitCode {
    let message = format!(
        "{} is not connected: run mesa sources connect {source}",
        label(source)
    );
    crate::output::fail_with(
        json,
        "not_found",
        &message,
        Some(json!({"connect": source})),
    )
}

/// `reconnectError`.
pub fn reconnect(json: bool, source: &str) -> ExitCode {
    let message = format!(
        "{} needs reconnecting: run mesa sources connect {source}",
        label(source)
    );
    crate::output::fail_with(
        json,
        "invalid_config",
        &message,
        Some(json!({"connect": source})),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_drops_unknown_keys_and_repeated_sites() {
        let raw = json!({"status": "connected", "x": 1, "accessToken": "a", "sites": [
            {"id": "1", "name": "A", "url": "u", "extra": true}, {"id": "1", "name": "B", "url": "v"}]});
        let parsed = parse(&raw).unwrap();
        assert_eq!(
            crate::js_json::compact(&parsed),
            r#"{"accessToken":"a","sites":[{"id":"1","name":"A","url":"u"}],"status":"connected"}"#
        );
        assert!(parse(&json!({"accessToken": "a", "sites": [], "status": "gone"})).is_none());
        let odd: String = ['\u{e9}', '\u{7f}', '\u{1f600}'].iter().collect();
        let want = ["\"", "\\u00e9", "\\u007f", "\\ud83d", "\\ude00", "\""].concat();
        assert_eq!(ascii_json(&json!(odd)), want);
    }
}
