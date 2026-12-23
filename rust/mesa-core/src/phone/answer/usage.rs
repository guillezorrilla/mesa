//! packages/core/src/phone/serve/usage.ts `phoneUsage`: `mesa usage`'s report cut for the phone.

use serde_json::{Map, Value, json};

use crate::usage::ledger::Row;

/// How many days, sessions and models a day the phone shows.
const DAYS: usize = 14;
const SESSIONS: usize = 40;
const MODELS: usize = 3;

/// `byCost`: costliest first, an unknown cost last; a stable sort keeps ties in order.
fn by_cost(list: &mut [Value]) {
    let cost = |v: &Value| v["cost"].as_f64().unwrap_or(-1.0);
    list.sort_by(|a, b| cost(b).total_cmp(&cost(a)));
}

/// `costBySession`: each session's summed estimated cost, null once a reading has no price.
fn cost_by_session(readings: &[Row], report: &Value) -> Map<String, Value> {
    let mut costs = Map::new();
    for row in readings {
        let session = row.session.clone();
        let next = match (costs.get(&session), row.estimated_cost_usd) {
            (Some(Value::Null), _) | (_, None) => Value::Null,
            (sum, Some(cost)) => crate::shared::formats::js_json::number(
                sum.and_then(Value::as_f64).unwrap_or(0.0) + cost,
            ),
        };
        costs.insert(session, next);
    }
    for item in report["unknown"].as_array().into_iter().flatten() {
        let session = item["session"].as_str().unwrap_or_default().to_owned();
        costs.insert(session, Value::Null);
    }
    costs
}

/// `phoneUsage`: from the ledger's readings and `mesa usage`'s report, the periods, the last 14 days with each day's costliest models,
/// each board session (phone rows) with its cost and context, costliest first, and `limits`, each
/// agent's Plan limits (usage/limits/mod.rs).
pub fn phone_usage(
    readings: &[Row],
    report: &Value,
    rows: &[Value],
    limits: Vec<Value>,
) -> Option<Value> {
    let costs = cost_by_session(readings, report);
    let mut sessions: Vec<Value> = rows
        .iter()
        .map(|row| {
            let id = row["id"].as_str().unwrap_or_default();
            json!({"id": row["id"], "title": row["title"], "project": row["project"],
                "cost": costs.get(id).cloned().unwrap_or(json!(0)), "context": row["context"]})
        })
        .collect();
    by_cost(&mut sessions);
    sessions.truncate(SESSIONS);
    let periods = &report["periods"];
    let daily = report["daily"].as_array()?;
    let days: Vec<Value> = daily[daily.len().saturating_sub(DAYS)..]
        .iter()
        .map(|d| {
            let mut models: Vec<Value> = d["models"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| json!({"model": m["model"], "cost": m["totals"]["estimatedCostUsd"]}))
                .collect();
            by_cost(&mut models);
            models.truncate(MODELS);
            json!({"day": d["day"], "cost": d["totals"]["estimatedCostUsd"],
                "excluded": d["totals"]["excluded"], "models": models})
        })
        .collect();
    let alerts: Vec<String> = report["alerts"]
        .as_array()?
        .iter()
        .map(crate::usage::service::alert_text)
        .collect::<Option<_>>()?;
    Some(json!({
        "today": periods["today"]["estimatedCostUsd"],
        "week": periods["7d"]["estimatedCostUsd"],
        "month": periods["month"]["estimatedCostUsd"],
        "excluded": {
            "today": periods["today"]["excluded"],
            "week": periods["7d"]["excluded"],
            "month": periods["month"]["excluded"],
        },
        "days": days,
        "sessions": sessions,
        "alerts": alerts,
        "limits": limits,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_and_orders_costs() {
        let reading = |session: &str, cost: Option<f64>| Row {
            id: String::new(),
            session: session.into(),
            agent: "claude".into(),
            native_session_id: String::new(),
            model: None,
            at: String::new(),
            source: String::new(),
            tier: None,
            tokens: Default::default(),
            price_version: None,
            estimated_cost_usd: cost,
            org: None,
            person: None,
        };
        let readings = [
            reading("a", Some(0.1)),
            reading("a", Some(0.2)),
            reading("b", None),
            reading("b", Some(5.0)),
            reading("c", Some(1.0)),
        ];
        let report = json!({
            "unknown": [{"session": "c", "reason": "x"}],
            "periods": {"today": {"estimatedCostUsd": 1, "excluded": 0},
                "7d": {"estimatedCostUsd": 2, "excluded": 1}, "month": {"estimatedCostUsd": 3, "excluded": 1}},
            "daily": [], "alerts": [{"period": "month", "thresholdUsd": 5}]
        });
        let row = |id: &str| json!({"id": id, "title": id, "project": "p", "context": null});
        let got = phone_usage(
            &readings,
            &report,
            &[row("c"), row("d"), row("a"), row("b")],
            vec![],
        )
        .unwrap();
        let order: Vec<&str> = got["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["id"].as_str().unwrap())
            .collect();
        assert_eq!(order, ["a", "d", "c", "b"]);
        assert_eq!(got["sessions"][0]["cost"], json!(0.30000000000000004));
        assert_eq!(
            got["alerts"][0],
            "Known estimated calendar month cost reached your $5.00 alert. Agents keep running."
        );
    }
}
