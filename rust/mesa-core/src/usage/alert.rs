//! The words of a reached cost alert (usage/alert.ts).

use serde_json::Value;

/// alert.ts `costAlertText`: the sentence a reached cost alert reads as.
pub fn alert_text(alert: &Value) -> Option<String> {
    let period = match alert["period"].as_str().unwrap_or_default() {
        "month" => "calendar month",
        p => p,
    };
    let usd = crate::shared::formats::js_json::usd(alert["thresholdUsd"].as_f64()?, Some(2));
    Some(format!(
        "Known estimated {period} cost reached your {usd} alert. Agents keep running."
    ))
}
