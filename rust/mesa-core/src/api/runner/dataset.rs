//! Decode the complete dataset before the first request. Never echo a cell or parser error.
use crate::api::Pair;
use csv::ReaderBuilder;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(
    tag = "format",
    content = "text",
    rename_all = "lowercase",
    deny_unknown_fields
)]
pub(super) enum Dataset {
    Csv(String),
    Json(String),
    Ndjson(String),
}

pub(super) fn variable(key: &str, value: String) -> Pair {
    Pair {
        key: key.into(),
        value,
        enabled: true,
        description: String::new(),
    }
}

pub(super) fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(_) if crate::api::checks::imprecise(value) => None,
        Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
        _ => None,
    }
}

fn keys<'a>(names: impl Iterator<Item = &'a str>) -> Result<(), &'static str> {
    let mut seen = HashSet::new();
    for key in names {
        if key.is_empty() || key.len() > 128 || !seen.insert(key) || seen.len() > 128 {
            return Err("Use up to 128 distinct, nonempty column names of up to 128 bytes.");
        }
    }
    Ok(())
}

pub(super) fn rows(data: Option<Dataset>) -> Result<Vec<Vec<Pair>>, &'static str> {
    let mut rows = vec![];
    match data {
        None => return Ok(vec![vec![]]),
        Some(Dataset::Csv(text)) => {
            let invalid = "Provide CSV with a header and equally sized rows.";
            let mut reader = ReaderBuilder::new()
                .has_headers(false)
                .from_reader(text.as_bytes())
                .into_records();
            let header = reader.next().ok_or(invalid)?.map_err(|_| invalid)?;
            keys(header.iter().map(str::trim))?;
            for row in reader.take(1001) {
                let row = row.map_err(|_| invalid)?;
                rows.push(
                    header
                        .iter()
                        .zip(&row)
                        .map(|(key, value)| variable(key.trim(), value.into()))
                        .collect(),
                );
            }
        }
        Some(data @ (Dataset::Json(_) | Dataset::Ndjson(_))) => {
            let invalid = "Use a JSON array of objects, or one object per line for NDJSON, with string, number or boolean values. Quote large identifiers to preserve precision.";
            let values: Vec<serde_json::Map<String, Value>> = match &data {
                Dataset::Ndjson(text) => text
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .take(1001)
                    .map(serde_json::from_str)
                    .collect(),
                Dataset::Json(text) | Dataset::Csv(text) => serde_json::from_str(text),
            }
            .map_err(|_| invalid)?;
            for row in values.into_iter().take(1001) {
                keys(row.keys().map(|key| key.trim()))?;
                rows.push(
                    row.into_iter()
                        .map(|(key, value)| {
                            Ok(variable(key.trim(), scalar(&value).ok_or(invalid)?))
                        })
                        .collect::<Result<_, &'static str>>()?,
                );
            }
        }
    }
    if !(1..=1000).contains(&rows.len()) {
        return Err("Use 1 to 1000 dataset rows.");
    }
    Ok(rows)
}
