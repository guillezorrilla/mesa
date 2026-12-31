//! Read part of a captured body by JSONPath (RFC 9535) or XPath 1.0. Nothing is fetched or run.
use serde::Deserialize;
use serde_json::{Value, json};
use sxd_xpath::{Context, Factory, Value as Found};

const MOST: usize = 500;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    /// `$` starts a JSONPath. Anything else is an XPath.
    query: String,
    body: String,
}

fn json_path(query: &str, body: &str) -> Result<Vec<Value>, String> {
    let path = serde_json_path::JsonPath::parse(query)
        .map_err(|e| format!("Check the JSONPath at character {}.", e.position() + 1))?;
    let body: Value = serde_json::from_str(body).map_err(|_| "This body is not one JSON value.")?;
    Ok(path.query(&body).into_iter().cloned().collect())
}

fn xpath(query: &str, body: &str) -> Result<Vec<Value>, String> {
    const INVALID: &str = "This body is not well-formed XML, or has a DTD.";
    let package = sxd_document::parser::parse(body).map_err(|_| INVALID)?;
    let document = package.as_document();
    let mut context = Context::new();
    let root = document
        .root()
        .children()
        .into_iter()
        .find_map(|child| child.element())
        .ok_or(INVALID)?;
    for namespace in root.namespaces_in_scope() {
        context.set_namespace(namespace.prefix(), namespace.uri());
    }
    const QUERY: &str = "Check the XPath. Only prefixes the root element declares are known.";
    let path = Factory::new().build(query).ok().flatten().ok_or(QUERY)?;
    Ok(
        match path
            .evaluate(&context, document.root())
            .map_err(|_| QUERY)?
        {
            Found::Nodeset(nodes) => nodes
                .document_order()
                .into_iter()
                .map(|node| json!(node.string_value()))
                .collect(),
            Found::Boolean(value) => vec![json!(value)],
            Found::Number(value) => vec![json!(value)],
            Found::String(value) => vec![json!(value)],
        },
    )
}

pub(super) fn command(source: &str) -> Result<(Value, String), String> {
    let Input { query, body } = serde_json::from_str(source)
        .map_err(|_| "Pipe JSON with a query and the body it reads on stdin.")?;
    let query = query.trim();
    if query.is_empty() || query.len() > 1024 || body.len() > 4 << 20 {
        return Err("Use a query up to 1024 characters and a body up to 4 MiB.".into());
    }
    let (kind, mut matches) = if query.starts_with('$') {
        ("JSONPath", json_path(query, &body)?)
    } else {
        ("XPath", xpath(query, &body)?)
    };
    let count = matches.len();
    matches.truncate(MOST);
    // As text, so a large number is not rounded on its way to the screen.
    let matches: Vec<String> = matches
        .iter()
        .map(|value| match value {
            Value::String(text) if kind == "XPath" => text.clone(),
            value => value.to_string(),
        })
        .collect();
    let text = matches.join("\n");
    Ok((json!({"kind":kind,"count":count,"matches":matches}), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(query: &str, body: &str) -> Result<Value, String> {
        command(&json!({"query":query,"body":body}).to_string()).map(|(data, _)| data)
    }

    #[test]
    fn both_languages_read_a_body() {
        let body = r#"{"ships":[{"id":9007199254740993,"open":true},{"id":2,"open":false}]}"#;
        let found = ask("$.ships[?@.open==true].id", body).unwrap();
        assert_eq!(found["matches"], json!(["9007199254740993"]));
        assert_eq!(ask("$.none", body).unwrap()["count"], 0);
        assert!(ask("$.ships[", body).unwrap_err().contains("character"));
        let xml = r#"<f:fleet xmlns:f="urn:fleet"><f:ship id="1">Kelp</f:ship><f:ship id="2">Buoy</f:ship></f:fleet>"#;
        let found = ask("//f:ship[@id='2']", xml).unwrap();
        assert_eq!(found["matches"], json!(["Buoy"]));
        assert_eq!(
            ask("count(//f:ship)", xml).unwrap()["matches"],
            json!(["2.0"])
        );
        assert!(ask("//f:ship[", xml).is_err());
        let dtd = r#"<!DOCTYPE a [<!ENTITY b SYSTEM "file:///etc/hosts">]><a>&b;</a>"#;
        assert!(ask("/a", dtd).is_err());
    }
}
