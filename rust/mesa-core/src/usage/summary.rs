//! Usage rows summed (usage/summary.ts): by period, local day, model and provider; and the words of a
//! cost alert a sum reached.

use serde_json::{Value, json};

use crate::shared::formats::js_json::number;
use crate::usage::ledger::Row;

/// usage/summary.ts `usageTotals`: each field summed over the rows that know it, in their order;
/// null only when none does and some session is left out.
pub fn totals(rows: &[&Row], unknown: &[&str]) -> Value {
    let mut excluded: Vec<&str> = Vec::new();
    for id in unknown.iter().copied().chain(
        rows.iter()
            .filter(|r| r.estimated_cost_usd.is_none())
            .map(|r| r.session.as_str()),
    ) {
        if !excluded.contains(&id) {
            excluded.push(id);
        }
    }
    let sum = |read: &dyn Fn(&Row) -> Option<f64>| -> Value {
        let mut total: Option<f64> = None;
        for row in rows {
            if let Some(v) = read(row) {
                total = Some(total.unwrap_or(0.0) + v);
            }
        }
        match total {
            Some(t) => number(t),
            None if excluded.is_empty() => Value::from(0),
            None => Value::Null,
        }
    };
    json!({
        "events": rows.len(),
        "input": sum(&|r| r.tokens.input.map(|n| n as f64)),
        "output": sum(&|r| r.tokens.output.map(|n| n as f64)),
        "cacheRead": sum(&|r| r.tokens.cache_read.map(|n| n as f64)),
        "cacheWrite": sum(&|r| r.tokens.cache_write.map(|n| n as f64)),
        "estimatedCostUsd": sum(&|r| r.estimated_cost_usd),
        "excluded": excluded.len(),
    })
}

/// `byModel`: rows split by provider and model, in first-seen order.
pub fn by_model(rows: &[&Row]) -> Value {
    let mut buckets: Vec<((&str, &str), Vec<&Row>)> = Vec::new();
    for row in rows {
        let key = (
            row.agent.as_str(),
            row.model.as_deref().unwrap_or("unknown model"),
        );
        match buckets.iter_mut().find(|(k, _)| *k == key) {
            Some((_, bucket)) => bucket.push(row),
            None => buckets.push((key, vec![row])),
        }
    }
    buckets.iter().map(|((agent, model), found)| json!({"agent": agent, "model": model, "totals": totals(found, &[])})).collect()
}

/// `summarizeUsage`: periods, the last 90 local days, and the 90 days by model and by provider.
/// `unknown` sessions (id, start, end) count in each span they overlap. `None` when a local
/// day is not sure.
pub fn summarize(rows: &[Row], now: i64, unknown: &[(String, i64, Option<i64>)]) -> Option<Value> {
    let today = crate::shared::local_time::day_number(now)?;
    let day_start = |back: i64| crate::shared::local_time::midnight(today - back);
    let span = |found: &[&Row], from: i64, until: i64| {
        let ids: Vec<&str> = unknown
            .iter()
            .filter(|(_, start, end)| *start < until && end.is_none_or(|e| e > from))
            .map(|(id, _, _)| id.as_str())
            .collect();
        totals(found, &ids)
    };
    let times: Vec<(i64, &Row)> = rows
        .iter()
        .map(|r| Some((crate::shared::formats::schema::iso_ms(&r.at)?, r)))
        .collect::<Option<_>>()?;
    let since = |from: i64| {
        let found: Vec<&Row> = times
            .iter()
            .filter(|(at, _)| *at >= from && *at <= now)
            .map(|(_, r)| *r)
            .collect();
        span(&found, from, now)
    };
    let first = day_start(89)?;
    let recent: Vec<(i64, &Row)> = times
        .iter()
        .filter(|(at, _)| *at >= first && *at <= now)
        .copied()
        .collect();
    let mut by_day: Vec<(String, Vec<&Row>)> = Vec::new();
    for (at, row) in &recent {
        let day = crate::shared::local_time::at(*at)?.day();
        match by_day.iter_mut().find(|(d, _)| *d == day) {
            Some((_, bucket)) => bucket.push(row),
            None => by_day.push((day, vec![row])),
        }
    }
    let (_, _, day_of_month, _) = crate::shared::state::civil(today * 86_400_000);
    let month = crate::shared::local_time::midnight(today - (day_of_month - 1))?;
    let periods = json!({
        "today": since(day_start(0)?), "7d": since(day_start(6)?), "30d": since(day_start(29)?),
        "90d": since(first), "month": since(month),
    });
    let mut daily = Vec::new();
    for index in 0..90 {
        let start = day_start(89 - index)?;
        let day = crate::shared::local_time::day_of(today - (89 - index));
        let found: Vec<&Row> = by_day
            .iter()
            .find(|(d, _)| *d == day)
            .map(|(_, f)| f.clone())
            .unwrap_or_default();
        let until = day_start(88 - index)?.min(now);
        daily.push(
            json!({"day": day, "totals": span(&found, start, until), "models": by_model(&found)}),
        );
    }
    let recent_rows: Vec<&Row> = recent.iter().map(|(_, r)| *r).collect();
    let mut agents: Vec<&str> = Vec::new();
    for row in &recent_rows {
        if !agents.contains(&row.agent.as_str()) {
            agents.push(row.agent.as_str());
        }
    }
    let agents: Vec<Value> = agents
        .iter()
        .map(|agent| {
            let found: Vec<&Row> = recent_rows
                .iter()
                .copied()
                .filter(|r| r.agent == *agent)
                .collect();
            json!({"agent": agent, "totals": totals(&found, &[])})
        })
        .collect();
    Some(
        json!({"periods": periods, "daily": daily, "breakdown": by_model(&recent_rows), "agents": agents}),
    )
}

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
