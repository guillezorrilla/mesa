//! What keeps a bot's waits from running it for ever: how many are open at once, and how often it may
//! wait again on the same thing with no word from the person.

use serde_json::{Map, Value};

use crate::bots::crew::{self, Crew};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::iso_ms;

pub(super) const OPEN: usize = 10;
/// How often a bot waits again on one pull request, or for a time, by itself.
const AGAIN: usize = 3;

/// Refuses a wait of the bot `name` on the pull request `url`, or for a time with none, once it has
/// made `AGAIN` more after its first and the person said nothing since.
pub(super) fn again(
    call: &Call,
    name: &str,
    ledger: &Map<String, Value>,
    url: Option<&str>,
) -> Result<(), Failure> {
    let runs = ledger["runs"].as_array().map_or(&[][..], Vec::as_slice);
    let over: Vec<i64> = ended(runs, name, url);
    if over.len() <= AGAIN {
        return Ok(());
    }
    let said = last_word(call, name, runs)?;
    if over
        .iter()
        .filter(|at| said.is_none_or(|said| **at > said))
        .count()
        <= AGAIN
    {
        return Ok(());
    }
    let on = url.map_or("for a time".to_owned(), |url| format!("on {url}"));
    Err(Failure::usage(format!(
        "{name} waited {on} {} times with no word from the person: say here where it stands and let them decide. A message from them lets you wait again",
        AGAIN + 1
    )))
}

/// When each wait the bot made itself on `url` was over, but for those cancelled.
fn ended(runs: &[Value], name: &str, url: Option<&str>) -> Vec<i64> {
    let own = runs.iter().filter(|run| {
        run["rule"]["when"] == "once"
            && run["rule"]["bot"] == name
            && run["trigger"]["session"].is_string()
            && run["trigger"]["prUrl"].as_str() == url
            && run["status"] != "cancelled"
    });
    own.filter_map(|run| iso_ms(run["trigger"]["at"].as_str()?))
        .collect()
}

/// When the person last wrote to the bot or to one of its workers.
fn last_word(call: &Call, name: &str, runs: &[Value]) -> Result<Option<i64>, Failure> {
    let crew = Crew::load(call)?;
    let events = crate::profile::context::path_of(call, "events");
    let asked: Vec<&str> = runs
        .iter()
        .filter(|run| run["rule"]["bot"] == name && run["rule"]["when"] != "once")
        .filter_map(|run| run["rule"]["prompt"].as_str())
        .collect();
    let id_of = |r: &Value| r["id"].as_str().unwrap_or_default().to_owned();
    let chats = crew
        .records()
        .filter(|r| crew.bot_of(&id_of(r)) == Some(name) && !crew::is_check(r));
    let said = chats.flat_map(|chat| {
        let events = crate::hooks::events::read(events.as_ref(), &id_of(chat)).unwrap_or_default();
        // What a worker is started with is its task, from the session above it.
        let first = usize::from(chat["bot"] != name);
        let prompts = events.into_iter().filter(|e| {
            let text = e.get("payload").and_then(|p| p["prompt"].as_str());
            e["event"] == "UserPromptSubmit" && crate::hooks::events::parent(e) && text.is_some()
        });
        let text = |e: &Map<String, Value>| {
            e["payload"]["prompt"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        prompts
            .skip(first)
            .filter(|e| is_persons(&text(e), &asked))
            .filter_map(|e| iso_ms(e["at"].as_str()?))
            .collect::<Vec<_>>()
    });
    Ok(said.max())
}

/// Whether a person wrote the prompt `text`: not Mesa, whose own start with its name, nor a rule,
/// which `asked` it. What comes from Slack is a person's too.
fn is_persons(text: &str, asked: &[&str]) -> bool {
    let first = text.lines().next().unwrap_or_default();
    let mesa = first.starts_with("[mesa]") && !first.contains(" asked you from Slack, in ");
    // A rule's words come whole, and what it is about under them.
    let rule = |p: &&str| {
        let rest = text.strip_prefix(p.trim());
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('\n'))
    };
    !mesa && !first.starts_with("<task-notification>") && !asked.iter().any(rule)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_persons_words_are_told_from_mesas_and_a_rules() {
        let asked = ["Read the tides"];
        for persons in [
            "Look at it again",
            "Read the tides of Friday too",
            "[mesa] Wren (U0OWNER) asked you from Slack, in https://lantern-cove.slack.com/a",
        ] {
            assert!(is_persons(persons, &asked), "{persons}");
        }
        for not in [
            "[mesa] A wait you made is over",
            "[mesa] from session a1b2c3d4 (cove), an agent",
            "Read the tides\n\n[mesa] PR #7",
        ] {
            assert!(!is_persons(not, &asked), "{not}");
        }
    }

    #[test]
    fn only_the_bots_own_waits_on_the_same_thing_count() {
        let run = |bot: &str, session: Value, url: Value, status: &str| {
            let mut run = json!({"rule": {"when": "once", "bot": bot}, "status": status,
                "trigger": {"at": "2026-01-02T09:00:00.000Z"}});
            for (key, value) in [("session", session), ("prUrl", url)] {
                if !value.is_null() {
                    run["trigger"][key] = value;
                }
            }
            run
        };
        let (by, url) = (
            json!("home0001"),
            json!("https://github.com/acme/web/pull/7"),
        );
        let runs = [
            run("scout", by.clone(), url.clone(), "done"),
            run("scout", by.clone(), url.clone(), "cancelled"),
            run("scout", Value::Null, url.clone(), "done"),
            run("scout", by.clone(), Value::Null, "done"),
            run("wren", by, url.clone(), "done"),
        ];
        assert_eq!(ended(&runs, "scout", url.as_str()).len(), 1);
        assert_eq!(ended(&runs, "scout", None).len(), 1);
    }
}
