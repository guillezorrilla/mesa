//! A Decision as its action's receipt keeps it: the `decisions` entries.

use serde_json::{Map, Value, json};

/// schema.ts `decisionEntries` of a Decision with no key value in its labels.
pub fn decision_entries(decision: &Value) -> Vec<Value> {
    decision_entries_with(decision, &|t: &str| t.to_owned())
}

/// `redactedLabels`: each label redacted, kept distinct with ` (2)`, ` (3)`...
fn redacted_labels(labels: &[&str], redact: &dyn Fn(&str) -> String) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for label in labels {
        let clean = redact(label);
        let mut unique = clean.clone();
        let mut n = 2;
        while out.iter().any(|(_, u)| *u == unique) {
            unique = format!("{clean} ({n})");
            n += 1;
        }
        // A Map keeps a repeated label's first place and its last value.
        match out.iter_mut().find(|(l, _)| l == label) {
            Some(slot) => slot.1 = unique,
            None => out.push(((*label).to_owned(), unique)),
        }
    }
    out
}

/// schema.ts `decisionEntries(decision, redact)`: one entry per answer, its question's id as
/// `question`, its numbers to 6 decimals (`sixDecimals`), its labels redacted and kept distinct,
/// with the backend, in ReceiptSchema's order.
pub fn decision_entries_with(decision: &Value, redact: &dyn Fn(&str) -> String) -> Vec<Value> {
    fn six(v: &Value) -> Value {
        match v {
            Value::Number(n) => crate::shared::formats::js_json::number(
                (n.as_f64().unwrap_or(0.0) * 1e6 + 0.5).floor() / 1e6,
            ),
            Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), six(v))).collect()),
            other => other.clone(),
        }
    }
    let find = |labels: &[(String, String)], l: &str| {
        labels
            .iter()
            .find(|(k, _)| k == l)
            .map_or_else(|| redact(l), |(_, v)| v.clone())
    };
    let backend = &decision["backend"];
    let answers: Vec<&Value> = decision["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let ids: Vec<&str> = answers
        .iter()
        .map(|a| a["id"].as_str().unwrap_or_default())
        .collect();
    let questions = redacted_labels(&ids, redact);
    answers
        .iter()
        .map(|a| {
            let names: Vec<&str> = a["probabilities"]
                .as_object()
                .map(|m| m.keys().map(String::as_str).collect())
                .unwrap_or_default();
            let labels = redacted_labels(&names, redact);
            let mut entry = Map::new();
            entry.insert(
                "question".into(),
                json!(find(&questions, a["id"].as_str().unwrap_or_default())),
            );
            for (k, v) in a
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| *k != "id")
            {
                let v = match (k.as_str(), v) {
                    ("probabilities", Value::Object(m)) => {
                        Value::Object(m.iter().map(|(l, p)| (find(&labels, l), six(p))).collect())
                    }
                    ("answer", Value::String(s)) if a["kind"] == "Choice" => {
                        json!(find(&labels, s))
                    }
                    _ => six(v),
                };
                entry.insert(k.clone(), v);
            }
            entry.insert("backend".into(), backend.clone());
            Value::Object(entry)
        })
        .collect()
}
