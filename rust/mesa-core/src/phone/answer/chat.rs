//! Chat's newest runs in phone order. Large tool input, output and patches travel only on tap.
use serde_json::{Value, json};

use crate::vault::map::clip;

pub(super) fn work(messages: &[Value], limit: usize) -> Vec<Value> {
    let mut steps = Vec::new();
    let mut newer = 0;
    let mut prompts = 0;
    let mut planned = false;
    for message in messages {
        if message["from"] == "agent" {
            newer += 1;
        } else if message["from"] == "you" {
            prompts += 1;
        }
        for step in message["steps"].as_array().into_iter().flatten().rev() {
            if steps.len() == limit {
                return steps;
            }
            let mut row = json!({"id":step["id"], "newer":newer, "newerMessages":newer + prompts,
                "status":step["status"]});
            let target = step["target"].as_str().unwrap_or_default();
            match step["kind"].as_str() {
                Some("thought") => {
                    row["type"] = json!("thought");
                    row["line"] = step["line"].clone();
                }
                Some("edit") => {
                    row["type"] = json!("edit");
                    row["path"] = json!(target);
                    row["added"] = step["added"].clone();
                    row["removed"] = step["removed"].clone();
                }
                kind => {
                    row["type"] = json!("tool");
                    row["kind"] = json!(kind.unwrap_or("other"));
                    row["name"] = json!(step["name"].as_str().unwrap_or_default());
                    row["target"] = json!(clip(target, 160));
                }
            }
            for key in ["visible", "elapsedMs", "quietAt", "startedAt"] {
                if let Some(value) = step.get(key) {
                    row[key] = value.clone();
                }
            }
            if !planned && let Some(plan) = step["plan"].as_array() {
                planned = true;
                if !plan.is_empty() && plan.len() <= 50 {
                    row["plan"] = Value::Array(plan.iter().map(|task| {
                        json!({"text":clip(task["text"].as_str().unwrap_or_default(), 240),"status":task["status"]})
                    }).collect());
                }
            }
            steps.push(row);
        }
    }
    steps
}

pub(super) fn opened(messages: &Value, id: &str) -> Option<Value> {
    let step = messages
        .as_array()?
        .iter()
        .rev()
        .filter_map(|m| m["steps"].as_array())
        .flatten()
        .find(|s| s["id"] == id)?;
    let text = match step["kind"].as_str() {
        Some("edit") => step["hunk"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        Some("thought") => step["thinking"].as_str()?.to_owned(),
        _ => step["output"].as_str().unwrap_or_default().to_owned(),
    };
    let mut answer = json!({"text":text});
    if let Some(input) = step["input"].as_str() {
        answer["input"] = json!(input);
    }
    Some(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_placed_by_replies_and_large_fields_wait_for_a_tap() {
        let rows = json!([{"from":"agent","text":"Done"},{"from":"steps","steps":[
            {"id":"a","kind":"command","input":"pwd","output":"tides","status":"done"},
            {"id":"b","kind":"edit","target":"map","hunk":["-a","+b"],"added":1,"removed":1,"status":"done"},
            {"id":"c","kind":"plan","status":"done","plan":[{"text":"Check","status":"completed"}]}
        ]}]);
        let steps = work(rows.as_array().unwrap(), 60);
        assert_eq!(steps[0]["plan"][0]["text"], "Check");
        assert_eq!(steps[1]["path"], "map");
        assert_eq!(steps[2]["newer"], 1);
        assert!(steps[2].get("input").is_none() && steps[2].get("output").is_none());
        assert_eq!(
            opened(&rows, "a"),
            Some(json!({"text":"tides","input":"pwd"}))
        );
        assert_eq!(opened(&rows, "b").unwrap()["text"], "-a\n+b");
    }
}
