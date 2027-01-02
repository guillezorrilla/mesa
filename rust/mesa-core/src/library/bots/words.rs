//! A bot's parts in the words a person reads.

use serde_json::{Value, json};

/// When a rule with `trigger` runs.
fn when(trigger: &Value) -> String {
    let mut rule = trigger.clone();
    rule["project"] = json!("its project");
    crate::automations::words::when_words(&rule)
}

fn cron(cron: &Value) -> String {
    when(&json!({"when": "cron", "cron": cron}))
}

/// What wakes the bot of `file`: each rule and check-in with when.
pub fn wakes(file: &Value) -> Vec<Value> {
    let rules = file["rules"].as_array().into_iter().flatten();
    let rules = rules.map(|rule| json!({"name": rule["name"], "when": when(rule)}));
    let checkins = file["checkIns"].as_object().into_iter().flatten();
    let checkins = checkins.map(|(preset, at)| json!({"name": preset, "when": cron(at)}));
    rules.chain(checkins).collect()
}

/// What `part` is.
pub fn title(part: &str) -> String {
    let (kind, name) = part.split_once(':').unwrap_or((part, ""));
    match kind {
        "purpose" => "What it is for".into(),
        "goals" => "Its goals".into(),
        "runs-on" => "What it runs on".into(),
        "lessons" => "Its lessons".into(),
        "skill" => format!("The skill {name}"),
        "check-in" => format!("The {name} check-in"),
        "rule" => format!("When {name} runs"),
        "prompt" => format!("What {name} asks"),
        _ => format!("{name}, which this Mesa does not know"),
    }
}

/// `value` of `part` as text; none when it has none.
pub fn value(part: &str, value: Option<&Value>) -> Option<String> {
    let value = value?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    Some(match part.split_once(':').map_or(part, |(kind, _)| kind) {
        "goals" => {
            let mut lines = Vec::new();
            for goal in value.as_array().into_iter().flatten() {
                lines.push(format!(
                    "{} ({})",
                    text(&goal["text"]),
                    text(&goal["state"])
                ));
                for m in crate::bots::goals::milestones(goal) {
                    let target = m["target"]
                        .as_str()
                        .map_or(String::new(), |t| format!(", target {t}"));
                    lines.push(format!(
                        "  {}: {}{target} ({})",
                        text(&m["text"]),
                        text(&m["measure"]),
                        text(&m["state"])
                    ));
                }
            }
            lines.join("\n")
        }
        "runs-on" => {
            let given = value.as_object().into_iter().flatten();
            given.map(|(_, v)| text(v)).collect::<Vec<_>>().join(", ")
        }
        "lessons" => {
            let lessons = value.as_array().into_iter().flatten().map(text);
            lessons.collect::<Vec<_>>().join("\n")
        }
        "skill" => "on".into(),
        "check-in" => cron(value),
        "rule" => when(value),
        "purpose" | "prompt" => text(value),
        // Each with the rule, goal or milestone it is in, if any.
        _ => {
            let each = value.as_array().into_iter().flatten().map(|found| {
                let said = crate::shared::formats::js_json::compact(&found[1]);
                let whose = found[0].as_str();
                whose.map_or(said.clone(), |whose| format!("{whose}: {said}"))
            });
            each.collect::<Vec<_>>().join("\n")
        }
    })
}
