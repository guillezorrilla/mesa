//! defuddle.ts `_extractSchemaOrgData` and metadata.ts `getSchemaProperty`: a page's schema.org
//! JSON-LD, read as Defuddle reads it. `Err` names data whose reading this port does not settle:
//! a script JSON.parse and serde_json could read apart, strings Defuddle decodes as HTML (with
//! `&` or `<`), numbers it would format, and objects whose key order JavaScript reorders.

use html_markdown::dom::Dom;
use serde_json::Value;

use crate::constants::sel;
use crate::utils::trim;

/// `_extractSchemaOrgData`: each script's data, a `@graph` spread into its items.
pub fn extract(d: &Dom) -> Result<Vec<Value>, &'static str> {
    let mut items = Vec::new();
    for script in sel!(r#"script[type="application/ld+json"]"#).all(d, 0) {
        let text = d.text_content(script);
        let line_comment = text
            .split(['\n', '\r', '\u{2028}', '\u{2029}'])
            .any(|l| crate::utils::trim(l).starts_with("//"));
        if line_comment || text.contains("CDATA") || text.contains("/*") || text.contains("*/") {
            return Err("schema.org data with comments or CDATA, which Defuddle strips first");
        }
        let Ok(data) = serde_json::from_str::<Value>(trim(&text)) else {
            // JSON.parse may read what serde_json refuses (a lone surrogate, a huge number).
            return Err("schema.org data serde_json does not read");
        };
        vouch(&data)?;
        match data.get("@graph") {
            Some(Value::Array(graph)) => items.extend(graph.iter().cloned()),
            _ => items.push(data),
        }
    }
    Ok(items)
}

/// Every string plain text, and no key JavaScript orders apart from the source.
fn vouch(v: &Value) -> Result<(), &'static str> {
    match v {
        Value::String(s) if s.contains(['&', '<']) => {
            Err("schema.org text Defuddle decodes as HTML")
        }
        Value::Array(items) => items.iter().try_for_each(vouch),
        Value::Object(map) => {
            for (k, x) in map {
                if k == "__proto__" || (!k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())) {
                    return Err("schema.org keys JavaScript orders or treats apart");
                }
                vouch(x)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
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
fn search(data: &Value, props: &[&str], exact: bool) -> Result<Vec<String>, &'static str> {
    match data {
        Value::String(s) => Ok(if props.is_empty() {
            vec![s.clone()]
        } else {
            vec![]
        }),
        Value::Array(items) => {
            if let Some(index) = props
                .first()
                .and_then(|p| p.strip_prefix('[')?.strip_suffix(']'))
                .filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))
            {
                let i: usize = index
                    .parse()
                    .map_err(|_| "a schema.org index out of range")?;
                return match items.get(i) {
                    Some(x) if truthy(x) => search(x, &props[1..], exact),
                    _ => Ok(vec![]),
                };
            }
            if props.is_empty() && items.iter().all(|x| x.is_string() || x.is_number()) {
                if items.iter().any(Value::is_number) {
                    return Err("a schema.org number Defuddle formats as text");
                }
                return Ok(items
                    .iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect());
            }
            let mut out = Vec::new();
            for x in items {
                out.extend(search(x, props, exact)?);
            }
            Ok(out)
        }
        Value::Object(map) => {
            let Some((&current, rest)) = props.split_first().filter(|(p, _)| !p.is_empty()) else {
                return match map.get("name") {
                    Some(Value::String(s)) if !s.is_empty() => Ok(vec![s.clone()]),
                    Some(x) if truthy(x) => Err("a schema.org name that is not text"),
                    _ => Ok(vec![]),
                };
            };
            if let Some(x) = map.get(current) {
                return search(x, rest, true);
            }
            if !exact {
                let mut nested = Vec::new();
                for x in map.values() {
                    if matches!(x, Value::Object(_) | Value::Array(_) | Value::Null) {
                        nested.extend(search(x, props, false)?);
                    }
                }
                if !nested.is_empty() {
                    return Ok(nested);
                }
            }
            Ok(vec![])
        }
        _ => Ok(vec![]),
    }
}

/// `getSchemaProperty(schemaOrgData, property)`: the distinct values found, joined with `, `.
pub fn property(data: &[Value], property: &str) -> Result<String, &'static str> {
    let root = Value::Array(data.to_vec());
    let props: Vec<&str> = property.split('.').collect();
    let mut results = search(&root, &props, true)?;
    if results.is_empty() {
        results = search(&root, &props, false)?;
    }
    let mut unique: Vec<String> = Vec::new();
    for r in results {
        if !r.is_empty() && !unique.contains(&r) {
            unique.push(r);
        }
    }
    Ok(unique.join(", "))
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
        let p = |path| super::property(&data, path).unwrap();
        assert_eq!(p("headline"), "Hi");
        assert_eq!(p("author.name"), "Ada, Bo");
        assert_eq!(p("publisher.name"), "Copper");
        assert_eq!(p("url"), "x");
        assert_eq!(p("datePublished"), "");
        assert!(super::property(&[json!({"keywords": [1, 2]})], "keywords").is_err());
    }
}
