//! What `mesa bots set` takes: each field of a bot, its value checked before anything is written,
//! and when a change of it takes effect.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::schema::js_trim;

/// When a change takes effect: at once, or in the bot's next Home session.
pub(crate) const NOW: &str = "now";
pub(crate) const NEXT: &str = "next-session";

/// Each field and when a change of it applies, in the order `mesa bots show` lists them.
const FIELDS: &[(&str, &str)] = &[
    ("name", NOW),
    ("purpose", NEXT),
    ("project", NEXT),
    ("agent", NEXT),
    ("model", NEXT),
    ("effort", NEXT),
];
/// Fields a bot can be without: an empty value takes them away.
const OPTIONAL: &[&str] = &["project", "model", "effort"];

fn usage(message: String) -> Failure {
    Failure::new("usage", message)
}

/// When a change of `key` applies.
pub(crate) fn applies(key: &str) -> &'static str {
    FIELDS
        .iter()
        .find(|(name, _)| *name == key)
        .map_or(NEXT, |(_, when)| when)
}

/// The fields and values of `mesa bots set`, each field once.
pub(crate) fn pairs(words: &[String]) -> Result<Vec<(&str, &str)>, Failure> {
    if words.is_empty() || !words.len().is_multiple_of(2) {
        let message =
            "give each field its value: mesa bots set <name> <key> <value> [<key> <value>...]";
        return Err(usage(message.into()));
    }
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for pair in words.chunks(2) {
        let key = pair[0].as_str();
        if !FIELDS.iter().any(|(name, _)| *name == key) {
            let names: Vec<&str> = FIELDS.iter().map(|(name, _)| *name).collect();
            let message = format!("a bot has no {key}; its fields are {}", names.join(", "));
            return Err(usage(message));
        }
        if pairs.iter().any(|(given, _)| *given == key) {
            return Err(usage(format!("{key} is given twice")));
        }
        pairs.push((key, &pair[1]));
    }
    Ok(pairs)
}

/// `text` put in the record `bot` as its `key`; the purpose is its note's (bots/note.rs).
pub(crate) fn put(bot: &mut Value, key: &str, text: &str) -> Result<(), Failure> {
    let text = js_trim(text);
    let Some(record) = bot.as_object_mut() else {
        return Ok(());
    };
    if text.is_empty() && OPTIONAL.contains(&key) {
        record.shift_remove(key);
        return Ok(());
    }
    let value = match key {
        "name" if !crate::bots::store::is_name(text) => {
            let message = format!(
                "a bot's name is lowercase letters, digits and dashes, at most 40, such as scout, not {text}"
            );
            return Err(usage(message));
        }
        "agent" if !crate::bots::store::AGENTS.contains(&text) => {
            return Err(usage(format!(
                "a bot's agent is claude or codex, not {text}"
            )));
        }
        _ => json!(text),
    };
    record.insert(key.into(), value);
    Ok(())
}

/// Whether the whole record `bot` can start a session: its project is registered, and its agent
/// takes its model and effort.
pub(crate) fn check(call: &Call, bot: &Value) -> Result<(), Failure> {
    if let Some(project) = bot["project"].as_str() {
        crate::projects::registry::registered_failure(call, project)?;
    }
    let agent = bot["agent"].as_str().unwrap_or_default();
    let refusal = crate::agents::command::session_model_refusal(
        agent,
        bot["model"].as_str(),
        bot["effort"].as_str(),
    );
    refusal.map_or(Ok(()), |message| Err(usage(message)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn reads_each_field_once_with_its_value() {
        let given = words(&["model", "sonnet", "purpose", "Watch"]);
        assert_eq!(
            pairs(&given).unwrap(),
            [("model", "sonnet"), ("purpose", "Watch")]
        );
        for wrong in [
            &[][..],
            &["model"],
            &["tide", "1"],
            &["model", "a", "model", "b"],
        ] {
            assert_eq!(pairs(&words(wrong)).unwrap_err().code, "usage", "{wrong:?}");
        }
    }

    #[test]
    fn an_empty_value_takes_an_optional_field_away_and_no_other() {
        let mut bot = json!({"name": "scout", "agent": "claude", "model": "sonnet"});
        put(&mut bot, "model", " ").unwrap();
        assert_eq!(bot, json!({"name": "scout", "agent": "claude"}));
        assert!(put(&mut bot, "name", "").is_err());
        assert!(put(&mut bot, "name", "Scout").is_err());
        assert!(put(&mut bot, "agent", "antigravity").is_err());
    }
}
