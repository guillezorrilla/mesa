//! Derive fixed descriptions from the already redacted response, never echo server text.
use serde_json::Value;
use tungstenite::http::StatusCode;

pub(super) fn reason(status: u16) -> &'static str {
    StatusCode::from_u16(status)
        .ok()
        .and_then(|code| code.canonical_reason())
        .unwrap_or(match status {
            400..500 => "Request rejected",
            500.. => "Server error",
            _ => "Response",
        })
}

pub(super) fn hint(status: u16, body: &str) -> Option<&'static str> {
    if !matches!(status, 401 | 422 | 503) {
        return None;
    }
    let data: Value = serde_json::from_str(body).ok()?;
    match status {
        401 if data["error"] == "invalid_token" => {
            let expired = matches!(
                (minute(&data["validUntil"]), minute(&data["serverTime"])),
                (Some(end), Some(now)) if now > end
            );
            Some(if expired {
                "The server time is past the token's expiry time. Refresh the token."
            } else {
                "The server rejected the token. Check or refresh it."
            })
        }
        422 if data["field"] == "quantity" && data["packSize"].as_u64().is_some_and(|n| n > 1) => {
            Some(
                "The server rejected the quantity. Check whether it must be a multiple of the pack size.",
            )
        }
        503 if data["forwarded"] == true
            && data["acknowledged"] == false
            && data["commit"] == "unknown" =>
        {
            Some(if data["availableWorkers"] == 0 {
                "The service reported no available workers. It forwarded the request but received no confirmation."
            } else {
                "The service forwarded the request but received no confirmation."
            })
        }
        _ => None,
    }
}

// Compare only valid same-day UTC clock readings.
fn minute(value: &Value) -> Option<u16> {
    let [
        a @ b'0'..=b'2',
        b @ b'0'..=b'9',
        b':',
        c @ b'0'..=b'5',
        d @ b'0'..=b'9',
        b'Z',
    ] = *value.as_str()?.as_bytes()
    else {
        return None;
    };
    let hours = (a - b'0') * 10 + b - b'0';
    (hours < 24).then_some(u16::from(hours) * 60 + u16::from((c - b'0') * 10 + d - b'0'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_only_supported_details() {
        assert!(
            hint(
                401,
                r#"{"error":"invalid_token","validUntil":"10:00Z","serverTime":"10:01Z"}"#
            )
            .unwrap()
            .contains("expiry")
        );
        assert!(
            !hint(
                401,
                r#"{"error":"invalid_token","validUntil":"10:00Z","serverTime":"25:01Z"}"#
            )
            .unwrap()
            .contains("expiry")
        );
        assert!(hint(422, r#"{"field":"quantity","packSize":6}"#).is_some());
        assert!(
            hint(
                503,
                r#"{"forwarded":true,"acknowledged":false,"commit":"unknown","availableWorkers":0}"#
            )
            .unwrap()
            .contains("no available workers")
        );
        assert!(hint(503, r#"{"forwarded":true}"#).is_none());
    }
}
