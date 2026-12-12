//! JSON as `JSON.parse` reads it and `JSON.stringify(value, null, gap)` writes it, for files core
//! reads and rewrites whole (agents/hooks.ts `read` and `write`). A text whose parse JavaScript
//! could see differently is `None`, for the original: a number that is not a safe integer (JS
//! writes `1.0` as `1`), a key JS orders first (an array index) or treats apart (`__proto__`).

use serde_json::Value;

/// `JSON.parse(text)`, when serde_json reads it as JavaScript does.
pub fn parse(text: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(text).ok()?;
    plain(&value).then_some(value)
}

/// Whether every number and key of `value` round-trips through JavaScript unchanged.
fn plain(value: &Value) -> bool {
    const SAFE: u64 = (1 << 53) - 1;
    match value {
        Value::Number(n) => {
            n.as_u64().is_some_and(|n| n <= SAFE)
                || n.as_i64().is_some_and(|n| n.unsigned_abs() <= SAFE)
        }
        Value::Array(items) => items.iter().all(plain),
        Value::Object(map) => map.iter().all(|(k, v)| {
            let index = !k.is_empty()
                && k.bytes().all(|b| b.is_ascii_digit())
                && (k == "0" || !k.starts_with('0'));
            !index && k != "__proto__" && plain(v)
        }),
        _ => true,
    }
}

/// `/\n([ \t]+)\S/.exec(text)?.[1]`: the first indented line's indent.
pub fn indent_of(text: &str) -> Option<&str> {
    // JavaScript's \s, which \S excludes.
    let space = |c: char| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    };
    text.match_indices('\n').find_map(|(at, _)| {
        let rest = &text[at + 1..];
        let run = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let next = rest[run..].chars().next()?;
        (run > 0 && !space(next)).then(|| &rest[..run])
    })
}

/// `JSON.stringify(value, null, gap)`; a gap past ten characters is cut to ten, as JS cuts it.
pub fn stringify(value: &Value, gap: &str) -> String {
    let gap: String = gap.chars().take(10).collect();
    let mut out = String::new();
    write(value, &gap, "", &mut out);
    out
}

fn write(value: &Value, gap: &str, indent: &str, out: &mut String) {
    let inner = format!("{indent}{gap}");
    let (open, close, items): (char, char, Vec<(Option<&String>, &Value)>) = match value {
        Value::Array(items) => ('[', ']', items.iter().map(|v| (None, v)).collect()),
        Value::Object(map) => ('{', '}', map.iter().map(|(k, v)| (Some(k), v)).collect()),
        Value::String(s) => return quote(s, out),
        other => return out.push_str(&other.to_string()),
    };
    out.push(open);
    if items.is_empty() {
        return out.push(close);
    }
    for (i, (key, item)) in items.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if !gap.is_empty() {
            out.push('\n');
            out.push_str(&inner);
        }
        if let Some(key) = key {
            quote(key, out);
            out.push_str(if gap.is_empty() { ":" } else { ": " });
        }
        write(item, gap, &inner, out);
    }
    if !gap.is_empty() {
        out.push('\n');
        out.push_str(indent);
    }
    out.push(close);
}

/// QuoteJSONString: `"` and the backslash escaped, the short escapes, other controls as `\u00xx`.
fn quote(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_as_json_stringify_does() {
        let text =
            "{\"a\":[1,{\"b\":\"x\\\"\u{5c}u0001\\n\"}],\"c\":{},\"d\":[],\"e\":null,\"f\":-3}";
        let v = parse(text).unwrap();
        assert_eq!(stringify(&v, ""), text);
        let pretty = "{\n  \"a\": [\n    1,\n    {\n      \"b\": \"x\\\"\u{5c}u0001\\n\"\n    }\n  ],\n  \"c\": {},\n  \"d\": [],\n  \"e\": null,\n  \"f\": -3\n}";
        assert_eq!(stringify(&v, "  "), pretty);
        assert!(parse("{\"a\":1.5}").is_none());
        assert!(parse("{\"1\":1}").is_none());
        assert!(parse("{\"01\":1}").is_some());
        assert_eq!(indent_of("{\n\n\t\"a\": 1\n}"), Some("\t"));
        assert_eq!(indent_of("{}"), None);
    }
}
