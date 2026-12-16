//! A bot's standing goals and their milestones, kept on its record in bots.yaml: what its
//! Heartbeat and check-ins work toward. The commands that change them are #1389's.

use serde_json::Value;

use crate::shared::schema::*;

const STATES: &[&str] = &["active", "paused", "done"];

pub(crate) fn schema() -> S {
    let line = || Text {
        trim: true,
        min: 1,
        max: 500,
    };
    let reading = obj(vec![("at", Time), ("value", line()), ("note", opt(line()))]);
    let milestone = obj(vec![
        ("id", line()),
        ("text", line()),
        ("state", Enum(STATES)),
        ("measure", line()),
        ("target", opt(line())),
        ("readings", def(list(reading), Value::Array(Vec::new()))),
    ]);
    list(obj(vec![
        ("id", line()),
        ("text", line()),
        ("state", Enum(STATES)),
        ("milestones", def(list(milestone), Value::Array(Vec::new()))),
    ]))
}

/// The active ones of `items`, goals or milestones.
fn active(items: &Value) -> impl Iterator<Item = &Value> {
    let items = items.as_array().into_iter().flatten();
    items.filter(|item| item["state"] == "active")
}

/// Whether `bot` has a goal to work toward.
pub(crate) fn any(bot: &Value) -> bool {
    active(&bot["goals"]).next().is_some()
}

/// The active goals of `bot` as the lines of a prompt, each with its active milestones, their
/// measure, target and latest reading.
pub(crate) fn lines(bot: &Value) -> String {
    let text = |item: &Value, key: &str| item[key].as_str().unwrap_or_default().to_owned();
    let mut lines = Vec::new();
    for goal in active(&bot["goals"]) {
        lines.push(format!("- {}", text(goal, "text")));
        for milestone in active(&goal["milestones"]) {
            let mut line = format!(
                "  - {}: {}",
                text(milestone, "text"),
                text(milestone, "measure")
            );
            if let Some(target) = milestone["target"].as_str() {
                line.push_str(&format!(", target {target}"));
            }
            let readings = milestone["readings"].as_array();
            if let Some(last) = readings.and_then(|readings| readings.last()) {
                let day: String = text(last, "at").chars().take(10).collect();
                line.push_str(&format!(", was {} on {day}", text(last, "value")));
            }
            lines.push(line);
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn says_the_active_goals_with_their_latest_readings() {
        let milestone = |text: &str, state: &str| {
            json!({"id": text, "text": text, "state": state, "measure": "wrong heights", "target": "0",
                "readings": [{"at": "2026-01-01T09:00:00.000Z", "value": "7"}, {"at": "2026-01-02T09:00:00.000Z", "value": "4"}]})
        };
        let bot = json!({"goals": [
            {"id": "a", "text": "Keep the tables right", "state": "active",
                "milestones": [milestone("None wrong", "active"), milestone("Old", "done")]},
            {"id": "b", "text": "Rest", "state": "paused", "milestones": []},
        ]});
        assert!(any(&bot) && !any(&json!({"goals": [{"state": "done"}]})) && !any(&json!({})));
        assert_eq!(
            lines(&bot),
            "- Keep the tables right\n  - None wrong: wrong heights, target 0, was 4 on 2026-01-02"
        );
    }
}
