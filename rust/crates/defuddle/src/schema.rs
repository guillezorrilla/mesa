//! defuddle.ts `_extractSchemaOrgData` and metadata.ts `getSchemaProperty`: a page's schema.org
//! JSON-LD, read as Defuddle reads it (its `_decodeHTMLEntities` of each string is linkedom's
//! textarea round trip, which keeps the text as it is). shortcut: serde_json keeps an object's keys
//! in source order where JavaScript lists integer keys first, and numbers read as text in Rust's
//! formatting.

use html_markdown::dom::Dom;
use serde_json::Value;

use crate::constants::sel;
use crate::utils::trim;

/// `_extractSchemaOrgData`: each script's data, a `@graph` spread into its items.
pub fn extract(d: &Dom) -> Vec<Value> {
    let mut items = Vec::new();
    for script in sel!(r#"script[type="application/ld+json"]"#).all(d, 0) {
        let text = strip_comments(&d.text_content(script));
        // Data JSON.parse refuses is skipped, as Defuddle's catch does.
        let Ok(data) = serde_json::from_str::<Value>(trim(&text)) else {
            continue;
        };
        match data.get("@graph") {
            Some(Value::Array(graph)) => items.extend(graph.iter().cloned()),
            _ => items.push(data),
        }
    }
    items
}

/// The script's text without `/* */` comments, `//` comment lines, a CDATA wrapper or a lone
/// comment marker line.
fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        match rest[i + 2..].find("*/") {
            Some(j) => rest = &rest[i + 2 + j + 2..],
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    let lines: Vec<&str> = out
        .split('\n')
        .filter(|l| !trim(l).starts_with("//"))
        .collect();
    let joined = lines.join("\n");
    let t = trim(&joined);
    t.strip_prefix("<![CDATA[")
        .and_then(|r| r.strip_suffix("]]>"))
        .unwrap_or(t)
        .to_owned()
}

/// JavaScript truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// getSchemaProperty's `searchSchema`.
fn search(data: &Value, props: &[&str], exact: bool) -> Vec<String> {
    match data {
        Value::String(s) => {
            if props.is_empty() {
                vec![s.clone()]
            } else {
                vec![]
            }
        }
        Value::Array(items) => {
            if let Some(index) = props
                .first()
                .and_then(|p| p.strip_prefix('[')?.strip_suffix(']'))
                .filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))
            {
                return match index.parse::<usize>().ok().and_then(|i| items.get(i)) {
                    Some(x) if truthy(x) => search(x, &props[1..], exact),
                    _ => vec![],
                };
            }
            if props.is_empty() && items.iter().all(|x| x.is_string() || x.is_number()) {
                return items.iter().map(text_of).collect();
            }
            let mut out = Vec::new();
            for x in items {
                out.extend(search(x, props, exact));
            }
            out
        }
        Value::Object(map) => {
            let Some((&current, rest)) = props.split_first().filter(|(p, _)| !p.is_empty()) else {
                return match map.get("name") {
                    Some(x) if truthy(x) => vec![text_of(x)],
                    _ => vec![],
                };
            };
            if let Some(x) = map.get(current) {
                return search(x, rest, true);
            }
            if !exact {
                let mut nested = Vec::new();
                for x in map.values() {
                    if matches!(x, Value::Object(_) | Value::Array(_) | Value::Null) {
                        nested.extend(search(x, props, false));
                    }
                }
                if !nested.is_empty() {
                    return nested;
                }
            }
            vec![]
        }
        _ => vec![],
    }
}

/// `String(value)` of a JSON value.
fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Object(_) => "[object Object]".into(),
        Value::Array(items) => items.iter().map(text_of).collect::<Vec<_>>().join(","),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

/// `getSchemaProperty(schemaOrgData, property)`: the distinct values found, joined with `, `.
pub fn property(data: &[Value], property: &str) -> String {
    let root = Value::Array(data.to_vec());
    let props: Vec<&str> = property.split('.').collect();
    let mut results = search(&root, &props, true);
    if results.is_empty() {
        results = search(&root, &props, false);
    }
    let mut unique: Vec<String> = Vec::new();
    for r in results {
        if !r.is_empty() && !unique.contains(&r) {
            unique.push(r);
        }
    }
    unique.join(", ")
}

/// `_getSchemaText`: the first `text` or `articleBody` string, through nested arrays and `@graph`.
pub fn text(data: &Value, depth: usize) -> String {
    if depth > 10 || !truthy(data) {
        return String::new();
    }
    let items = match data {
        Value::Array(items) => items.clone(),
        x => vec![x.clone()],
    };
    for item in &items {
        if item.is_array() {
            let found = text(item, depth + 1);
            if !found.is_empty() {
                return found;
            }
            continue;
        }
        for key in ["text", "articleBody"] {
            if let Some(Value::String(s)) = item.get(key).filter(|s| truthy(s)) {
                return s.clone();
            }
        }
        if let Some(graph) = item.get("@graph").filter(|g| g.is_array()) {
            let found = text(graph, depth + 1);
            if !found.is_empty() {
                return found;
            }
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn reads_properties_as_defuddle_does() {
        let data = vec![
            json!({"@type": "BlogPosting", "headline": "Hi", "author": [{"name": "Ada"}, {"name": "Bo"}, {"name": "Ada"}], "publisher": {"name": "Copper", "logo": {"url": "x"}}}),
            json!({"@type": "WebSite", "name": "Site"}),
        ];
        let p = |path| super::property(&data, path);
        assert_eq!(p("headline"), "Hi");
        assert_eq!(p("author.name"), "Ada, Bo");
        assert_eq!(p("publisher.name"), "Copper");
        assert_eq!(p("url"), "x");
        assert_eq!(p("datePublished"), "");
        assert_eq!(
            super::property(&[json!({"keywords": [1, 2]})], "keywords"),
            "1, 2"
        );
    }
}
