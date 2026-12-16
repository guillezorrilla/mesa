//! One suggestion: read from the run's answer and checked by Mesa, and the template it is as a bot.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Value, json};

use crate::bots::templates::catalog;
use crate::cli::output::Failure;
use crate::shared::schema::*;
use crate::shared::yaml_list::parsed;

/// The most suggestions one run gives.
const MOST: usize = 5;
/// The fewest sessions that make work repeated.
const EVIDENCE: usize = 3;

fn line(max: usize) -> S {
    Text {
        trim: true,
        min: 1,
        max,
    }
}

/// What a suggestion says, in the run's answer and in the file.
pub(super) fn said() -> Vec<(&'static str, S)> {
    vec![
        ("name", line(60)),
        // All of it is shown before the person says yes: it is what the bot's rule does.
        ("purpose", line(200)),
        ("goal", line(200)),
        ("does", Items(Box::new(line(200)), 1, 3)),
        ("sessions", list(text())),
    ]
}

/// The suggestions in `answer` that hold, and how many did not: one that does not read, whose trigger is
/// none, or with fewer than three of the `sessions` it was given.
pub(super) fn read(
    answer: &str,
    sessions: &[Value],
    templates: &[Value],
) -> Result<(Vec<Value>, usize), Failure> {
    let unread = || Failure::internal("the run's answer is no list of suggestions");
    let (from, to) = (answer.find('{'), answer.rfind('}'));
    let (from, to) = from
        .zip(to)
        .filter(|(from, to)| from < to)
        .ok_or_else(unread)?;
    let answer: Value = serde_json::from_str(&answer[from..=to]).map_err(|_| unread())?;
    let all = answer["suggestions"].as_array().ok_or_else(unread)?;
    let held: Vec<Value> = all
        .iter()
        .filter_map(|given| held(given, sessions, templates))
        .take(MOST)
        .collect();
    let dropped = all.len() - held.len();
    Ok((held, dropped))
}

fn held(given: &Value, sessions: &[Value], templates: &[Value]) -> Option<Value> {
    let given = crate::bots::bot_file::texts(given, &crate::shared::untrusted::typeable);
    let mut idea = parsed(&Strip(said()), &given, "a suggestion").ok()?;
    let named = idea["sessions"].as_array()?.clone();
    let own: Vec<&Value> = sessions
        .iter()
        .filter(|s| named.contains(&s["id"]))
        .collect();
    if own.len() < EVIDENCE {
        return None;
    }
    idea["sessions"] = own.iter().map(|s| s["id"].clone()).collect();
    idea["since"] = own.iter().filter_map(|s| s["at"].as_str()).min()?.into();
    // Its project is the one most of its sessions were on.
    let on = |project: &Value| own.iter().filter(|s| s["project"] == *project).count();
    let project = own.iter().map(|s| &s["project"]).max_by_key(|p| on(p))?;
    if project != crate::sessions::record::store::GENERAL_PROJECT {
        idea["project"] = project.clone();
    }
    if templates.iter().any(|t| t["id"] == given["template"]) {
        idea["template"] = given["template"].clone();
    }
    for key in ["when", "cron", "pr"] {
        if let Some(value) = given["trigger"].get(key).filter(|value| value.is_string()) {
            idea[key] = value.clone();
        }
    }
    idea.get("when")?;
    as_template(&idea, templates).ok()?;
    Some(idea)
}

/// `idea` as the template its bot is made from: the one it names with its own words in it, else one
/// rule that does its purpose when its trigger says.
pub(super) fn as_template(idea: &Value, templates: &[Value]) -> Result<Value, Failure> {
    let text = |key: &str| idea[key].as_str().unwrap_or_default();
    let named = templates.iter().find(|t| t["id"] == idea["template"]);
    let mut made = match named {
        Some(template) => template.clone(),
        None => {
            let needs = match text("when") {
                "pr" => json!(["forge"]),
                "ticket" => json!(["tracker"]),
                _ => json!([]),
            };
            let mut rule = json!({"name": "ask", "note": idea["does"][0], "when": text("when")});
            for key in ["cron", "pr"] {
                if let Some(value) = idea.get(key) {
                    rule[key] = value.clone();
                }
            }
            rule["prompt"] = json!(format!(
                "Do what you are for once, now: {} Write to me only what I need to know or decide.",
                text("purpose")
            ));
            json!({"goals": [{}], "rules": [rule], "needs": needs})
        }
    };
    let id = crate::shared::slug::word_slug(text("name"), crate::bots::store::NAME_CHARS - 3);
    made["id"] = json!(id.unwrap_or_default());
    made["group"] = json!("From my sessions");
    made["name"] = idea["name"].clone();
    made["pitch"] = idea["purpose"].clone();
    made["purpose"] = idea["purpose"].clone();
    made["does"] = idea["does"].clone();
    made["goals"][0]["text"] = idea["goal"].clone();
    if let Some(made) = made.as_object_mut() {
        made.shift_remove("source");
    }
    let mut made = catalog::checked(Path::new("the suggestion"), &made)?;
    made["source"] = json!("sessions");
    Ok(made)
}

/// The words of `text` that say what it is about.
fn words(text: &str) -> HashSet<String> {
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.filter(|word| word.chars().count() > 3);
    words.map(str::to_lowercase).collect()
}

/// Whether `a` and `b` are about one thing: most of the words of the shorter are in the other.
pub(super) fn alike(a: &str, b: &str) -> bool {
    let (a, b) = (words(a), words(b));
    let fewest = a.len().min(b.len());
    // shortcut: words, not meaning; ask the Decision model when one that was dismissed comes back reworded.
    fewest > 0 && a.intersection(&b).count() * 3 >= fewest * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sessions() -> Vec<Value> {
        (1..=6)
            .map(|n| json!({"id": format!("tide000{n}"), "project": if n < 5 { "lantern-cove" } else { "General" },
                "at": format!("2026-01-0{n}T10:00:00.000Z"), "kind": "interactive", "goal": "Rewrite the tide fixture"}))
            .collect()
    }

    fn answer(change: impl Fn(&mut Value)) -> String {
        let mut idea = json!({"name": "Tide fixtures", "purpose": "Keep the tide fixtures right.",
            "goal": "The fixtures match the tables", "does": ["Compares them"], "template": null,
            "trigger": {"when": "cron", "cron": "0 9 * * 1"}, "sessions": ["tide0001", "tide0002", "tide0003", "made-up"]});
        change(&mut idea);
        format!(
            "Here it is:\n```json\n{}\n```",
            json!({"suggestions": [idea]})
        )
    }

    #[test]
    fn a_suggestion_stands_on_three_sessions_it_was_given() {
        let (held, dropped) = read(&answer(|_| {}), &sessions(), &[]).unwrap();
        assert_eq!(dropped, 0);
        assert_eq!(
            held[0]["sessions"],
            json!(["tide0001", "tide0002", "tide0003"])
        );
        assert_eq!(held[0]["since"], "2026-01-01T10:00:00.000Z");
        assert_eq!(held[0]["project"], "lantern-cove");
        let template = as_template(&held[0], &[]).unwrap();
        assert_eq!(
            (&template["id"], &template["rules"][0]["cron"]),
            (&json!("tide-fixtures"), &json!("0 9 * * 1"))
        );
    }

    #[test]
    fn what_does_not_hold_is_dropped_and_counted() {
        for change in [
            (|idea: &mut Value| idea["sessions"] = json!(["tide0001", "tide0001", "made-up"]))
                as fn(&mut Value),
            |idea| idea["trigger"] = json!({"when": "cron", "cron": "often"}),
            |idea| idea["trigger"] = json!({"when": "pr", "pr": "merged"}),
            |idea| idea["trigger"] = Value::Null,
            |idea| idea["does"] = json!([]),
            |idea| idea["goal"] = Value::Null,
        ] {
            let (held, dropped) = read(&answer(change), &sessions(), &[]).unwrap();
            assert_eq!((held.len(), dropped), (0, 1));
        }
        // A template it names gives it no trigger.
        let untimed = answer(|idea| {
            idea["template"] = json!("tides");
            idea["trigger"] = Value::Null;
        });
        let tides = json!({"id": "tides", "goals": [{}], "rules": []});
        assert_eq!(read(&untimed, &sessions(), &[tides]).unwrap().1, 1);
        assert!(read("Nothing repeats.", &sessions(), &[]).is_err());
        assert_eq!(
            read(r#"{"suggestions": []}"#, &sessions(), &[])
                .unwrap()
                .0
                .len(),
            0
        );
    }

    #[test]
    fn two_texts_are_alike_by_most_of_their_words() {
        assert!(alike(
            "Keep the tide fixtures in step with the tables",
            "Keep tide fixtures in step with published tables"
        ));
        assert!(!alike(
            "Keep the tide fixtures right",
            "Watch the checks of each pull request"
        ));
        assert!(!alike("", ""));
    }
}
