//! A proposal in a few words.

use serde_json::Value;

use crate::bots::proposals::kinds::as_word;

/// A proposal in a few words, for its card's title and its bot's report.
pub(crate) fn summary(proposal: &Value) -> String {
    let kind = proposal["kind"].as_str().unwrap_or_default();
    let (from, to) = (&proposal["from"], &proposal["to"]);
    let text = |item: &Value, key: &str| item[key].as_str().unwrap_or_default().to_owned();
    match kind {
        "goal" => {
            let state = match text(to, "state") {
                state if from["state"] == state.as_str() || from.is_null() => String::new(),
                state => format!(" ({state})"),
            };
            format!("goal: {}{state}", text(to, "text"))
        }
        "milestones" => {
            let items = to["milestones"].as_array().into_iter().flatten();
            let names: Vec<String> = items.map(|m| text(m, "text")).collect();
            let what = if names.len() == 1 {
                "milestone"
            } else {
                "milestones"
            };
            let goal = match text(proposal, "goalText") {
                goal if goal.is_empty() => "its goal".to_owned(),
                goal => format!("\"{goal}\""),
            };
            format!("{what} for {goal}: {}", names.join("; "))
        }
        "check-ins" | "heartbeat" => {
            let items = to.as_object().into_iter().flatten();
            let items: Vec<String> = items
                .map(|(preset, choice)| {
                    let when = choice["every"].as_str().or(choice["weekday"].as_str());
                    let on = if choice["on"] == true { "on" } else { "off" };
                    format!(
                        "{preset} {on}{}",
                        when.map_or(String::new(), |w| format!(" ({w})"))
                    )
                })
                .collect();
            items.join(", ")
        }
        "rule" if to.is_null() => format!("remove the rule {}", text(from, "name")),
        "rule" => format!("rule {}: {}", text(to, "name"), text(to, "prompt")),
        "new-bot" => format!("new bot {}", text(to, "name")),
        _ => {
            let said = |value: &Value| match as_word(value) {
                none if none.is_empty() => "default".to_owned(),
                word => word,
            };
            let items = to.as_object().into_iter().flatten();
            let items: Vec<String> = items
                .map(|(key, value)| format!("{key}: {} to {}", said(&from[key]), said(value)))
                .collect();
            items.join(", ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn says_a_proposal_in_a_few_words() {
        for (proposal, said) in [
            (
                json!({"kind": "model", "from": {"model": null}, "to": {"model": "opus"}}),
                "model: default to opus",
            ),
            (
                json!({"kind": "check-ins", "to": {"daily": {"on": false}, "weekly": {"on": true, "weekday": "monday"}}}),
                "daily off, weekly on (monday)",
            ),
            (
                json!({"kind": "goal", "from": {"text": "Rest", "state": "active"}, "to": {"text": "Rest", "state": "done"}}),
                "goal: Rest (done)",
            ),
            (
                json!({"kind": "rule", "from": {"name": "tides"}, "to": null}),
                "remove the rule tides",
            ),
            (
                json!({"kind": "milestones", "goalText": "Keep README.md short", "from": {"goal": "g2", "milestones": []}, "to": {"goal": "g2", "milestones": [{"text": "Under 20 lines"}]}}),
                "milestone for \"Keep README.md short\": Under 20 lines",
            ),
        ] {
            assert_eq!(summary(&proposal), said);
        }
    }
}
