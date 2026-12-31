//! Decode the complete dataset before the first request. Never echo a cell or parser error.
mod sheet;

use crate::api::{MASK, Pair};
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
    /// An Excel workbook, in base64.
    Xlsx(String),
}

const CSV: &str = "Provide CSV with a header and equally sized rows.";

/// What the data client answers, kept so a run repeats the same rows without the database.
#[derive(Deserialize)]
struct Queried {
    columns: Vec<String>,
    rows: Vec<Vec<Value>>,
    truncated: bool,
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

fn pairs<'a>(
    header: impl Iterator<Item = &'a str>,
    row: impl Iterator<Item = &'a str>,
) -> Vec<Pair> {
    header
        .zip(row)
        .map(|(key, value)| variable(key.trim(), value.into()))
        .collect()
}

fn queried(text: &str) -> Result<Vec<Vec<Pair>>, &'static str> {
    let saved: Queried = serde_json::from_str(text)
        .map_err(|_| "Use a JSON array of objects, or the saved rows of a data request.")?;
    if saved.truncated {
        return Err("These rows are not the whole answer. Raise the row limit and query again.");
    }
    keys(saved.columns.iter().map(|name| name.trim()))?;
    let row = |row: Vec<Value>| {
        if row.len() != saved.columns.len() {
            return Err("These saved rows are not complete. Query again.");
        }
        saved
            .columns
            .iter()
            .zip(row)
            .map(|(name, value)| match value {
                Value::String(text) if text == MASK => {
                    Err("Leave private columns out of the query. Their values are not kept.")
                }
                value => scalar(&value)
                    .map(|text| variable(name.trim(), text))
                    .ok_or("Select text, numbers and booleans. Give NULL a value with COALESCE."),
            })
            .collect()
    };
    saved.rows.into_iter().map(row).collect()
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
            let mut reader = ReaderBuilder::new()
                .has_headers(false)
                .from_reader(text.as_bytes())
                .into_records();
            let header = reader.next().ok_or(CSV)?.map_err(|_| CSV)?;
            keys(header.iter().map(str::trim))?;
            for row in reader.take(1001) {
                let row = row.map_err(|_| CSV)?;
                rows.push(pairs(header.iter(), row.iter()));
            }
        }
        Some(Dataset::Xlsx(encoded)) => {
            let mut sheet = sheet::rows(&encoded, 1002)?.into_iter();
            let header = sheet.next().ok_or("The first sheet is empty.")?;
            keys(header.iter().map(|name| name.trim()))?;
            for mut row in sheet {
                if row.len() > header.len() {
                    return Err("Name every column in the first row of the sheet.");
                }
                row.resize(header.len(), String::new());
                rows.push(pairs(
                    header.iter().map(String::as_str),
                    row.iter().map(String::as_str),
                ));
            }
        }
        Some(Dataset::Json(text)) if text.trim_start().starts_with('{') => {
            rows = queried(&text)?;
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
                Dataset::Json(text) | Dataset::Csv(text) | Dataset::Xlsx(text) => {
                    serde_json::from_str(text)
                }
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
