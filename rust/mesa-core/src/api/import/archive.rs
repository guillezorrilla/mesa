//! Read a ZIP in memory. Member names are labels, never filesystem destinations.
use std::io::{Cursor, Read};

use super::batch::{Member, TOTAL};
use super::{SOURCE_LIMIT, secret_in};
use crate::shared::formats::base64url;
use zip::ZipArchive;

const INPUT_LIMIT: u64 = (7 + SOURCE_LIMIT.div_ceil(3) * 4) as u64;
const LIMIT: &str =
    "Choose one ZIP up to 8 MiB, with at most 200 entries, 8 MiB each and 32 MiB in total.";
const INVALID: &str = "Cannot read this ZIP. Use an unencrypted stored or deflated archive.";

pub(super) fn members(bytes: &[u8]) -> Result<Vec<Member>, &'static str> {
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
    let mut members = Vec::with_capacity(zip.len());
    for index in 0..zip.len() {
        let fallback = format!("Entry {}", index + 1);
        let Ok(member) = zip.by_index(index) else {
            members.push((fallback, Err(INVALID.into())));
            continue;
        };
        if member.is_dir() {
            continue;
        }
        const UNSAFE: &str = "Skipped an unsafe path or link.";
        let Ok(name) = member.name() else {
            members.push((fallback, Err(UNSAFE.into())));
            continue;
        };
        if !member.is_file()
            || member.enclosed_name().is_none()
            || name.contains(['\\', ':'])
            || name.split('/').any(|part| matches!(part, "." | ".." | ""))
            || name.chars().any(char::is_control)
            || secret_in(name.as_bytes()).is_some()
        {
            members.push((fallback, Err(UNSAFE.into())));
            continue;
        }
        let file = name.into_owned();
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
        let text = match read {
            Ok(_) => String::from_utf8(raw).map_err(|_| "Expected UTF-8.".into()),
            Err(_) => Err("Corrupt ZIP member.".into()),
        };
        members.push((file, text));
    }
    if members.is_empty() {
        return Err("The ZIP has no files.");
    }
    Ok(members)
}
