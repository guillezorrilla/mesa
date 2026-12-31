//! Query starters from an introspection response, pasted or asked for with `INTROSPECTION`.
use serde_json::{Value, json};

/// Only what the starters read. Seven levels reach a required list of required items in a list.
pub(super) const INTROSPECTION: &str = "query IntrospectionQuery { __schema { queryType { name } mutationType { name } subscriptionType { name } types { kind name fields(includeDeprecated: true) { name args { name type { ...T } } type { ...T } } } } } fragment T on __Type { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } }";

const INVALID: &str = "Paste GraphQL introspection JSON with __schema, queryType and types.";

fn name(value: &Value) -> Result<&str, &'static str> {
    let name = value["name"].as_str().ok_or(INVALID)?;
    if name.is_empty()
        || name.starts_with(|c: char| c.is_ascii_digit())
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(INVALID);
    }
    Ok(name)
}

fn type_name(t: &Value) -> Result<String, &'static str> {
    match t["kind"].as_str() {
        Some("NON_NULL") => Ok(format!("{}!", type_name(&t["ofType"])?)),
        Some("LIST") => Ok(format!("[{}]", type_name(&t["ofType"])?)),
        _ => name(t).map(str::to_owned),
    }
}

pub(super) fn queries(source: &str) -> Result<Vec<Value>, &'static str> {
    if source.len() > 4 << 20 {
        return Err("Use a schema up to 4 MiB.");
    }
    let value: Value = serde_json::from_str(source).map_err(|_| INVALID)?;
    let schema = &value.get("data").unwrap_or(&value)["__schema"];
    if schema.is_null() && value["errors"].is_array() {
        return Err("Introspection returned errors. Check schema access or use a local export.");
    }
    let mut queries = Vec::new();
    for operation in ["query", "mutation", "subscription"] {
        let root_type = &schema[format!("{operation}Type")];
        if operation != "query" && root_type.is_null() {
            continue;
        }
        let root = name(root_type)?;
        let query = schema["types"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .find(|t| t["name"] == root)
            .ok_or(INVALID)?;

        for field in query["fields"].as_array().ok_or(INVALID)? {
            let key = name(field)?;
            let mut params = vec![];
            let mut args = vec![];
            let mut variables = json!({});
            for arg in field["args"].as_array().into_iter().flatten() {
                let id = name(arg)?;
                params.push(format!("${id}: {}", type_name(&arg["type"])?));
                args.push(format!("{id}: ${id}"));
                variables[id] = Value::Null;
            }
            let mut result = &field["type"];
            while matches!(result["kind"].as_str(), Some("LIST" | "NON_NULL")) {
                result = &result["ofType"];
            }
            let selection = match result["kind"].as_str() {
                Some("OBJECT" | "INTERFACE" | "UNION") => " { __typename }",
                _ => "",
            };
            let group = |parts: Vec<String>| {
                if parts.is_empty() {
                    String::new()
                } else {
                    format!("({})", parts.join(", "))
                }
            };
            let body = format!(
                "{operation} {key}{} {{\n  {key}{}{selection}\n}}",
                group(params),
                group(args)
            );
            queries.push(json!({"name":key,"body":body,"variables":variables}));
        }
    }
    if queries.is_empty() {
        return Err("The schema has no operation fields.");
    }
    Ok(queries)
}

pub(super) fn payload(
    body: &str,
    operation: &str,
    variables: &str,
) -> Result<String, &'static str> {
    let vars: Value = serde_json::from_str(variables)
        .ok()
        .filter(Value::is_object)
        .ok_or("Enter a JSON object for GraphQL variables.")?;
    if body.trim().is_empty() {
        return Err("Enter a GraphQL operation.");
    }
    let mut data = json!({"query":body,"variables":vars});
    if !operation.trim().is_empty() {
        data["operationName"] = json!(operation.trim());
    }
    Ok(data.to_string())
}

pub(super) fn response(text: &str) -> Result<Value, &'static str> {
    let invalid = "Expected a GraphQL response with data or errors.";
    let result: Value = serde_json::from_str(text).map_err(|_| invalid)?;
    if (result.get("data").is_none() && !result["errors"].is_array())
        || result
            .get("errors")
            .is_some_and(|errors| !errors.is_array())
        || !(result["data"].is_object() || result["data"].is_null())
    {
        return Err(invalid);
    }
    Ok(json!({"type":"graphql","data":result["data"],"errors":result["errors"]}))
}
