//! Dispatch only terminated events. IDs and retry hints persist between blocks.
use super::Emit;
use serde_json::json;
use std::io::BufRead;

pub(super) enum End {
    Eof,
    Complete,
}

pub(super) fn read(
    input: impl BufRead,
    expected: &str,
    initial: &str,
    stop_on: Option<&str>,
    emit: &mut Emit<'_>,
) -> Result<End, String> {
    events(input, expected, initial, stop_on, 500, emit)
}

/// For a reply cut into many small events. The byte limit of the body still holds.
pub(super) fn unbounded(input: impl BufRead, emit: &mut Emit<'_>) -> Result<End, String> {
    events(input, "", "", None, usize::MAX, emit)
}

fn events(
    input: impl BufRead,
    expected: &str,
    initial: &str,
    stop_on: Option<&str>,
    most: usize,
    emit: &mut Emit<'_>,
) -> Result<End, String> {
    let mut id = initial.to_owned();
    let mut retry = None;
    let mut name = String::new();
    let mut data = String::new();
    let mut line = vec![];
    let mut count = 0;
    let mut first = true;
    let mut cr = false;
    for byte in input.bytes() {
        let byte = byte.map_err(|_| "Cannot read event stream.")?;
        if cr && byte == b'\n' {
            cr = false;
            continue;
        }
        cr = byte == b'\r';
        if !cr && byte != b'\n' {
            line.push(byte);
            continue;
        }
        let text = String::from_utf8_lossy(&line);
        let text = if first {
            text.trim_start_matches('\u{feff}')
        } else {
            &text
        };
        first = false;
        if text.is_empty() {
            if stop_on == Some(name.as_str()) {
                return Ok(End::Complete);
            }
            if data.pop().is_some() {
                count += 1;
                let event = if name.is_empty() { "message" } else { &name };
                emit(
                    json!({"type":"event","sequence":count,"receivedAt":crate::shared::state::now_ms(),
                    "name":event,"id":id,"retryMs":retry,
                    "data":data,"matches":expected.is_empty() || event==expected}),
                )?;
                if count == most {
                    return Err("Stopped after 500 events. Resume with the last event ID.".into());
                }
                data.clear();
            }
            name.clear();
        } else {
            let (field, value) = text.split_once(':').unwrap_or((text, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            match field {
                "event" => name = value.to_owned(),
                "data" => {
                    data.push_str(value);
                    data.push('\n');
                }
                "id" if !value.contains('\0') => {
                    if value.len() > 1024 {
                        return Err("Event ID exceeded 1024 bytes.".into());
                    }
                    id = value.to_owned();
                }
                "retry" if value.bytes().all(|b| b.is_ascii_digit()) => {
                    if let Ok(ms) = value.parse::<u32>() {
                        retry = Some(ms);
                    }
                }
                _ => (),
            }
        }
        line.clear();
    }
    Ok(End::Eof)
}
