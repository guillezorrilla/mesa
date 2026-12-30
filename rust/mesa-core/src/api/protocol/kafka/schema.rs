//! Inline AsyncAPI payload schemas only. Reject unsupported constraints before connecting.
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Deserialize)]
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
#[serde(deny_unknown_fields)]
pub(super) struct Schema {
    #[serde(rename = "type")]
    kind: Kind,
    #[serde(default)]
    required: Vec<String>,
    #[serde(default)]
    properties: BTreeMap<String, Self>,
    items: Option<Box<Self>>,
}

impl Schema {
    pub(super) fn read(source: &str) -> Result<Option<Self>, String> {
        if source.trim().is_empty() {
            return Ok(None);
        }
        if source.len() > 64 << 10 {
            return Err("Use a Kafka payload schema up to 64 KiB.".into());
        }
        serde_json::from_str(source).map(Some).map_err(|_| {
            "Paste the AsyncAPI payload schema with only type, required, properties and items."
                .into()
        })
    }

    fn matches(&self, value: &Value) -> bool {
        match self.kind {
            Kind::Object => value.as_object().is_some_and(|fields| {
                self.required.iter().all(|k| fields.contains_key(k))
                    && self
                        .properties
                        .iter()
                        .all(|(k, s)| fields.get(k).is_none_or(|v| s.matches(v)))
            }),
            Kind::Array => value.as_array().is_some_and(|list| {
                self.items
                    .as_ref()
                    .is_none_or(|s| list.iter().all(|v| s.matches(v)))
            }),
            Kind::String => value.is_string(),
            Kind::Number => value.is_number(),
            Kind::Integer => value.is_i64() || value.is_u64(),
            Kind::Boolean => value.is_boolean(),
            Kind::Null => value.is_null(),
        }
    }
}

pub(super) fn check(text: &str, schema: Option<&Schema>) -> Result<(), String> {
    let value: Value = serde_json::from_str(text).map_err(|_| "Expected a Kafka JSON record.")?;
    if schema.is_some_and(|s| !s.matches(&value)) {
        return Err("Kafka record does not match the payload schema.".into());
    }
    Ok(())
}
