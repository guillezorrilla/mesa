//! A JSON Schema in the subset Mesa checks the same way everywhere. A keyword it does not know is
//! refused, so nothing passes that a full validator would fail.
use super::checks::pattern;
use regex::Regex;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Object,
    Array,
    String,
    Number,
    Integer,
    Boolean,
    Null,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Kinds {
    One(Kind),
    Any(Vec<Kind>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Others {
    Allowed(bool),
    Like(Box<Schema>),
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Schema {
    r#type: Option<Kinds>,
    required: Vec<String>,
    properties: BTreeMap<String, Self>,
    additional_properties: Option<Others>,
    items: Option<Box<Self>>,
    min_items: Option<usize>,
    max_items: Option<usize>,
    r#enum: Option<Vec<Value>>,
    minimum: Option<f64>,
    maximum: Option<f64>,
    min_length: Option<usize>,
    max_length: Option<usize>,
    pattern: Option<String>,
    /// The pattern, once read.
    #[serde(skip)]
    finds: Option<Regex>,
    #[serde(rename = "$schema")]
    draft: Option<String>,
    // These describe and check nothing.
    #[serde(rename = "title")]
    _title: IgnoredAny,
    #[serde(rename = "description")]
    _description: IgnoredAny,
    #[serde(rename = "default")]
    _default: IgnoredAny,
    #[serde(rename = "examples")]
    _examples: IgnoredAny,
}

/// Each compiled pattern may take 1 MiB.
const PATTERNS: usize = 64;
const KEYWORDS: &str = "type, required, properties, additionalProperties, items, minItems, maxItems, enum, minimum, maximum, minLength, maxLength and pattern";

impl Kind {
    fn is(self, value: &Value) -> bool {
        match self {
            Self::Object => value.is_object(),
            Self::Array => value.is_array(),
            Self::String => value.is_string(),
            Self::Number => value.is_number(),
            // 2.0 is a whole number too.
            Self::Integer => value.as_f64().is_some_and(|n| n.fract() == 0.0),
            Self::Boolean => value.is_boolean(),
            Self::Null => value.is_null(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::Array => "array",
            Self::String => "string",
            Self::Number => "number",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::Null => "null",
        }
    }
}

/// Equal as JavaScript compares them, where 1 and 1.0 are one number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

impl Schema {
    pub(super) fn read(source: &str) -> Result<Self, String> {
        if source.len() > 64 << 10 {
            return Err("Use a schema up to 64 KiB.".into());
        }
        let mut schema: Self = serde_json::from_str(source)
            .map_err(|_| format!("Use a JSON Schema with only {KEYWORDS}."))?;
        schema.sound(&mut 0)?;
        Ok(schema)
    }

    fn sound(&mut self, patterns: &mut usize) -> Result<(), String> {
        if let Some(draft) = &self.draft
            && !draft.contains("json-schema.org/draft-07/schema")
        {
            return Err("Use a schema of JSON Schema draft 7.".into());
        }
        if let Some(text) = &self.pattern {
            // Some validators read a leading slash as a pattern with flags.
            if text.starts_with('/') {
                return Err("Write the schema pattern without slashes around it.".into());
            }
            *patterns += 1;
            if *patterns > PATTERNS {
                return Err(format!("Use a schema with up to {PATTERNS} patterns."));
            }
            self.finds = Some(pattern::compiled(text, false)?);
        }
        let others = match &mut self.additional_properties {
            Some(Others::Like(schema)) => Some(schema.as_mut()),
            _ => None,
        };
        let named = self.properties.values_mut().chain(others);
        named
            .chain(self.items.as_deref_mut())
            .try_for_each(|schema| schema.sound(patterns))
    }

    /// Where the value first differs and how, without any text of the value.
    pub(super) fn fault(&self, value: &Value, at: &str) -> Option<String> {
        let place = if at.is_empty() { "The value" } else { at };
        if let Some(kinds) = &self.r#type {
            let kinds = match kinds {
                Kinds::One(kind) => std::slice::from_ref(kind),
                Kinds::Any(kinds) => kinds,
            };
            if !kinds.iter().any(|kind| kind.is(value)) {
                let names: Vec<_> = kinds.iter().map(|kind| kind.name()).collect();
                return Some(format!("{place} is not {}", names.join(" or ")));
            }
        }
        if let Some(listed) = &self.r#enum
            && !listed.iter().any(|item| same(item, value))
        {
            return Some(format!("{place} is not one of the listed values"));
        }
        match value {
            Value::Object(fields) => {
                if let Some(name) = self.required.iter().find(|k| !fields.contains_key(*k)) {
                    return Some(format!("{place} has no {name}"));
                }
                fields.iter().find_map(|(key, value)| {
                    match (self.properties.get(key), &self.additional_properties) {
                        (Some(schema), _) => schema.fault(value, &format!("{at}/{key}")),
                        (None, Some(Others::Allowed(false))) => {
                            Some(format!("{place} has a field the schema does not name"))
                        }
                        (None, Some(Others::Like(schema))) => {
                            schema.fault(value, &format!("{at}/*"))
                        }
                        _ => None,
                    }
                })
            }
            Value::Array(items) => {
                if self.min_items.is_some_and(|n| items.len() < n)
                    || self.max_items.is_some_and(|n| items.len() > n)
                {
                    return Some(format!("{place} has {} items", items.len()));
                }
                let schema = self.items.as_ref()?;
                let mut items = items.iter().enumerate();
                items.find_map(|(i, item)| schema.fault(item, &format!("{at}/{i}")))
            }
            Value::Number(number) => {
                let number = number.as_f64()?;
                let out = self.minimum.is_some_and(|n| number < n)
                    || self.maximum.is_some_and(|n| number > n);
                out.then(|| format!("{place} is out of range"))
            }
            Value::String(text) => {
                // Validators count a character outside the basic plane as one or as two. It has to
                // fit either way.
                if self.min_length.is_some_and(|n| text.chars().count() < n)
                    || self
                        .max_length
                        .is_some_and(|n| text.encode_utf16().count() > n)
                {
                    return Some(format!("{place} has another length"));
                }
                let found = pattern::finds(self.finds.as_ref()?, text);
                (!found).then(|| format!("{place} does not match its pattern"))
            }
            _ => None,
        }
    }
}

#[test]
fn a_schema_names_the_first_difference_and_refuses_what_it_cannot_check() {
    let schema = Schema::read(
        r#"{"$schema":"http://json-schema.org/draft-07/schema#","title":"Ship","type":"object",
        "required":["name"],"additionalProperties":false,"properties":{
        "name":{"type":"string","pattern":"^[A-Z]","maxLength":5},"crew":{"type":["integer","null"],"minimum":1},
        "ports":{"type":"array","minItems":1,"items":{"enum":["Kelp",2]}}}}"#,
    )
    .unwrap();
    for (value, fault) in [
        (r#"{"name":"Tern","crew":2.0,"ports":["Kelp",2.0]}"#, None),
        (r#"{"name":"Tern","crew":null}"#, None),
        ("[]", Some("The value is not object")),
        ("{}", Some("The value has no name")),
        (
            r#"{"name":"tern"}"#,
            Some("/name does not match its pattern"),
        ),
        (r#"{"name":"Terns!"}"#, Some("/name has another length")),
        (
            r#"{"name":"Tern","crew":1.5}"#,
            Some("/crew is not integer or null"),
        ),
        (r#"{"name":"Tern","crew":0}"#, Some("/crew is out of range")),
        (r#"{"name":"Tern","ports":[]}"#, Some("/ports has 0 items")),
        (
            r#"{"name":"Tern","ports":["Kelp","Bay"]}"#,
            Some("/ports/1 is not one of the listed values"),
        ),
        (
            r#"{"name":"Tern","berth":1}"#,
            Some("The value has a field the schema does not name"),
        ),
    ] {
        let value = serde_json::from_str(value).unwrap();
        assert_eq!(schema.fault(&value, "").as_deref(), fault);
    }
    for refused in [
        r#"{"oneOf":[]}"#,
        r#"{"format":"email"}"#,
        r##"{"$ref":"#"}"##,
        r#"{"items":[{}]}"#,
        r#"{"$schema":"http://json-schema.org/draft-04/schema#"}"#,
        r#"{"properties":{"a":{"not":{}}}}"#,
        r#"{"pattern":"(?=a)"}"#,
    ] {
        assert!(Schema::read(refused).is_err(), "{refused}");
    }
    let many = |count: usize| {
        let each = |n| (format!("p{n}"), serde_json::json!({"pattern": "a"}));
        let properties: serde_json::Map<_, _> = (0..count).map(each).collect();
        Schema::read(&serde_json::json!({ "properties": properties }).to_string())
    };
    assert!(many(PATTERNS).is_ok() && many(PATTERNS + 1).is_err());
}
