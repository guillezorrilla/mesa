//! Saved responses of one Postman request. Text up to 1 MiB is kept, with private values masked.
use super::super::{Value, address, id, text};
use super::{Unsupported, body, pairs};
use crate::api::Example;

/// The first twenty that fit. The rest count as unsupported.
pub(super) fn read(item: &Value) -> Result<Vec<Example>, String> {
    // The request itself already reported what its own URL and headers lost.
    let (mut warnings, mut unsupported) = (vec![], Unsupported::new());
    let mut kept = vec![];
    for saved in item["response"].as_array().into_iter().flatten() {
        let asked = match &saved["originalRequest"] {
            Value::Null => &item["request"],
            asked => asked,
        };
        let source = &asked["url"];
        let raw = asked
            .as_str()
            .or_else(|| source.as_str())
            .or_else(|| source["raw"].as_str())
            .unwrap_or_default();
        let method = asked["method"].as_str().unwrap_or("GET");
        let Some(status) = saved["code"]
            .as_u64()
            .and_then(|code| u16::try_from(code).ok())
            .filter(|code| (100..=599).contains(code))
        else {
            continue;
        };
        let answer = match &saved["body"] {
            Value::Null => "",
            Value::String(text) => text,
            _ => continue,
        };
        if kept.len() == 20 || !crate::api::model::token(method) {
            continue;
        }
        let example = Example {
            id: id()?,
            name: saved["name"]
                .as_str()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or("Example")
                .into(),
            method: method.to_ascii_uppercase(),
            url: address(raw, &mut warnings),
            headers: pairs(&asked["header"], &mut warnings, &mut unsupported),
            body: body::read(&asked["body"], &mut warnings, &mut unsupported).text,
            status,
            response_headers: pairs(&saved["header"], &mut warnings, &mut unsupported),
            response_body: text(&Value::from(answer)).into(),
        }
        .masked();
        if example.fits() && !example.url.is_empty() {
            kept.push(example);
        }
    }
    Ok(kept)
}
