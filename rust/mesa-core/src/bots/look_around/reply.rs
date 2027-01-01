//! What the agent of a look answers, read and checked: each step names one thing it was given, whose
//! link Mesa takes from there, never from the answer.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::shared::formats::js_json::object_in;
use crate::shared::formats::schema::*;
use crate::shared::formats::yaml_list::parsed;
use crate::shared::text::untrusted::{short, typeable};

/// The most suggestions that wait at once.
pub(crate) const MOST: usize = 5;
const TITLE_CHARS: usize = 80;
const WHY_CHARS: usize = 300;
const ASK_CHARS: usize = 1_000;

/// The steps of `answer` over `things`, numbered from 1, at most `most`, each thing once. One that does
/// not read is left out; an answer that is no list fails.
pub(crate) fn read(answer: &str, things: &[Value], most: usize) -> Result<Vec<Value>, Failure> {
    let unread = || Failure::internal("the answer is no list of next steps");
    let answer = object_in(answer).ok_or_else(unread)?;
    let steps = answer["steps"].as_array().ok_or_else(unread)?;
    let mut found: Vec<Value> = Vec::new();
    for step in steps {
        let Some(step) = suggestion(step, things) else {
            continue;
        };
        if found.len() < most && found.iter().all(|had| had["thing"] != step["thing"]) {
            found.push(step);
        }
    }
    Ok(found)
}

fn suggestion(step: &Value, things: &[Value]) -> Option<Value> {
    let schema = Strip(vec![
        ("about", PosInt),
        ("title", text()),
        ("why", text()),
        ("ask", text()),
    ]);
    let step = parsed(&schema, step, "a step").ok()?;
    let at = (step["about"].as_u64()? as usize).checked_sub(1)?;
    let thing = things.get(at)?;
    let said = |key: &str| step[key].as_str().unwrap_or_default();
    let ask = typeable(said("ask"));
    let ask: String = ask.trim().chars().take(ASK_CHARS).collect();
    let (title, why) = (
        short(said("title"), TITLE_CHARS)?,
        short(said("why"), WHY_CHARS)?,
    );
    if title.is_empty() || why.is_empty() || ask.is_empty() {
        return None;
    }
    let mut made = json!({"thing": thing["thing"], "stands": thing["stands"],
        "source": thing["source"], "title": title, "why": why, "ask": ask});
    for key in ["url", "session", "item"] {
        if let Some(link) = thing.get(key).filter(|link| link.is_string()) {
            made[key] = link.clone();
        }
    }
    Some(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_about_one_thing_it_was_given_and_takes_its_link_from_there() {
        let things = [
            json!({"thing": "ticket:jira:HBR-1", "stands": "To Do", "source": "ticket",
                "url": "https://tide.example.com/browse/HBR-1"}),
            json!({"thing": "session:ab12cd34", "stands": "asks", "source": "session", "session": "ab12cd34"}),
        ];
        let step = |about: u64, title: &str| {
            json!({"about": about, "title": title, "why": "It waits", "ask": "Do\u{200b} it",
                "url": "https://elsewhere.example.com"})
        };
        let steps = json!({"steps": [step(1, "Start HBR-1"), step(1, "Again"), step(3, "Nothing"),
            step(0, "Nothing"), step(2, ""), step(2, "Answer it")]});
        let found = read(&format!("Here:\n{steps}"), &things, 5).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0]["url"], "https://tide.example.com/browse/HBR-1");
        assert_eq!(found[0]["ask"], "Do it");
        assert_eq!(found[1]["session"], "ab12cd34");
        assert_eq!(read(&steps.to_string(), &things, 1).unwrap().len(), 1);
        assert!(read("no list", &things, 5).is_err());
    }
}
