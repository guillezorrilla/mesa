//! Inventory a ZIP in memory. Member names are labels, never filesystem destinations.
use std::io::{Cursor, Read};

use super::{REQUEST_LIMIT, SOURCE_LIMIT, parse, secret_in};
use crate::shared::formats::base64url;
use serde_json::{Value, json};
use zip::ZipArchive;

pub(in crate::api) const INPUT_LIMIT: u64 = (7 + SOURCE_LIMIT.div_ceil(3) * 4) as u64;
const TOTAL: usize = 32 << 20;
const LIMIT: &str =
    "Choose one ZIP up to 8 MiB, with at most 200 entries, 8 MiB each and 32 MiB in total.";
const INVALID: &str = "Cannot read this ZIP. Use an unencrypted stored or deflated archive.";

pub(in crate::api) fn preview(bytes: &[u8]) -> Result<Vec<Value>, &'static str> {
    // The desktop bridge transports text. The CLI also takes the original binary on stdin.
    let decoded;
    let bytes = if let Some(data) = bytes.strip_prefix(b"base64:") {
        if bytes.len() as u64 > INPUT_LIMIT {
            return Err(LIMIT);
        }
        decoded = base64url::from_standard(std::str::from_utf8(data).map_err(|_| INVALID)?)
            .ok_or(INVALID)?;
        decoded.as_slice()
    } else {
        bytes
    };
    if bytes.len() > SOURCE_LIMIT {
        return Err(LIMIT);
    }
    // Check the classic end record before allocating the index. ZipArchive coalesces
    // repeated names, which would silently lose entries. These budgets never need ZIP64.
    let end = bytes
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .and_then(|i| bytes.get(i..i + 22))
        .ok_or(INVALID)?;
    let entries = u16::from_le_bytes([end[10], end[11]]) as usize;
    if entries > 200 {
        return Err(LIMIT);
    }
    if end[4..8] != [0; 4] || end[8..10] != end[10..12] {
        return Err(INVALID);
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| INVALID)?;
    if zip.len() != entries {
        return Err("Use a single ZIP with unique member paths.");
    }
    if zip.decompressed_size().is_some_and(|n| n > TOTAL as u128) {
        return Err(LIMIT);
    }
    let mut remaining = TOTAL;
    let mut output = TOTAL;
    let mut requests = 0;
    let mut rows = Vec::new();
    let mut sources = vec![super::index::Source::default(); zip.len()];
    let mut credentials = std::collections::BTreeSet::new();
    let mut environments = Vec::new();
    for index in 0..zip.len() {
        let fallback = format!("Entry {}", index + 1);
        let Ok(member) = zip.by_index(index) else {
            rows.push(json!({"file":fallback,"error":INVALID}));
            continue;
        };
        if member.is_dir() {
            continue;
        }
        let Ok(name) = member.name() else {
            rows.push(json!({"file":fallback,"error":"Skipped an unsafe path or link."}));
            continue;
        };
        if !member.is_file()
            || member.enclosed_name().is_none()
            || name.contains(['\\', ':'])
            || name.split('/').any(|part| matches!(part, "." | ".." | ""))
            || name.chars().any(char::is_control)
            || secret_in(name.as_bytes()).is_some()
        {
            rows.push(json!({"file":fallback,"error":"Skipped an unsafe path or link."}));
            continue;
        }
        let file = name.into_owned();
        if !file.rsplit_once('.').is_some_and(|(_, ext)| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "json" | "yaml" | "yml" | "curl" | "xml" | "jmx"
            )
        }) {
            rows.push(json!({"file":file,"error":"Expected a JSON, YAML, XML, JMX or cURL file. Nested archives are not opened."}));
            continue;
        }
        let limit = remaining.min(SOURCE_LIMIT);
        if member.size() > limit as u64 {
            return Err(LIMIT);
        }
        let mut raw = Vec::new();
        let read = member.take(limit as u64 + 1).read_to_end(&mut raw);
        if raw.len() > limit {
            return Err(LIMIT);
        }
        remaining -= raw.len();
        if read.is_err() {
            rows.push(json!({"file":file,"error":"Corrupt ZIP member."}));
            continue;
        }
        let result = std::str::from_utf8(&raw)
            .map_err(|_| "Expected UTF-8.".to_owned())
            .and_then(parse);
        let row = match result {
            Ok(data) => {
                requests += data
                    .collections
                    .iter()
                    .map(|c| c.requests.len())
                    .sum::<usize>();
                if requests > REQUEST_LIMIT {
                    return Err("Split the ZIP into batches of at most 10000 requests.");
                }
                sources[rows.len()] = (&data).into();
                credentials.extend(data.credential_variables.iter().cloned());
                let row = json!({"file":file,"data":data});
                if !data.environments.is_empty() {
                    environments.push((rows.len(), data));
                }
                row
            }
            Err(error) => json!({"file":file,"error":error}),
        };
        output = output
            .checked_sub(row.to_string().len())
            .ok_or("The ZIP preview exceeds 32 MiB. Split the archive.")?;
        rows.push(row);
    }
    if rows.is_empty() {
        return Err("The ZIP has no files.");
    }
    // An environment may precede the collection that marks a key as private.
    for (index, mut data) in environments {
        let mut cleared = false;
        for pair in data
            .environments
            .iter_mut()
            .flat_map(|env| &mut env.variables)
        {
            if credentials.contains(pair.key.trim())
                && !pair.value.is_empty()
                && !super::placeholder(&pair.value)
            {
                pair.value.clear();
                pair.enabled = false;
                cleared = true;
            }
        }
        if cleared {
            super::warn(
                &mut data.warnings,
                "Cleared variables used for credentials in this export. Relink them locally.",
            );
            let row = &mut rows[index];
            output += row.to_string().len();
            row["data"] = json!(data);
            output = output
                .checked_sub(row.to_string().len())
                .ok_or("The ZIP preview exceeds 32 MiB. Split the archive.")?;
        }
    }
    for (row, references) in rows.iter_mut().zip(super::index::reconcile(sources)?) {
        if !references.is_empty() {
            row["data"]["references"] = json!(references);
        }
    }
    Ok(rows)
}
